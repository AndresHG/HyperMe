use std::collections::BTreeSet;
use std::ops::RangeInclusive;
use std::time::Instant;

use hyperme_core::meeting::{Do, Event, Hearing, Kind, Meeting};
use hyperme_core::meeting_recorder::DEADLINE;

use super::*;

const DEVICE: u32 = 48_000;

fn ms(ms: u64) -> At {
    At::from_millis(ms)
}

/// What the made-up system does, and what was asked of it.
#[derive(Default)]
struct Script {
    now: At,
    /// Starts of these sides wait for an answer.
    waits: BTreeSet<Side>,
    /// What the system says of a side; of one that is not here, that it is allowed.
    access: BTreeMap<Side, Access>,
    /// A stream does not stop, not even when it is let go.
    clings: bool,
    /// This one alone does not.
    hangs: Option<usize>,
    /// A start fails after its stream has begun.
    breaks: bool,
    /// The rate of the next stream; 0 is [`DEVICE`].
    rate: u32,
    asked: usize,
    /// How many times closing a stream was tried.
    tries: usize,
    /// The streams by the order in which they were asked for. Each is there from then on: it may
    /// give sound before its start has returned.
    feeds: BTreeMap<usize, (Feed, Flow, u32)>,
    closed: BTreeSet<usize>,
}

#[derive(Clone, Default)]
struct Fake(Arc<(Mutex<Script>, Condvar)>);

struct FakeStream(usize);

impl Fake {
    fn script(&self) -> MutexGuard<'_, Script> {
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn waits_for(&self, side: Side) {
        self.script().waits.insert(side);
    }

    fn answer(&self) {
        self.script().waits.clear();
        self.0.1.notify_all();
    }

    fn at(&self, now: At) {
        self.script().now = now;
    }

    fn says(&self, side: Side, access: Access) {
        self.script().access.insert(side, access);
    }

    /// A block of `length` that comes at `came`, as soon as it was captured.
    fn say(&self, stream: usize, came: At, length: Duration, value: f32) {
        self.say_late(
            stream,
            came,
            Some(came.saturating_sub(length)),
            length,
            value,
        );
    }

    /// A block of `length` that comes at `came`, and when the system says that it was captured.
    fn say_late(
        &self,
        stream: usize,
        came: At,
        captured: Option<At>,
        length: Duration,
        value: f32,
    ) {
        let script = self.script();
        let (feed, _, rate) = &script.feeds[&stream];
        let frames = length.as_millis() as usize * *rate as usize / 1000;
        feed.put(came, captured, &vec![value; frames], 1);
    }

    fn end(&self, stream: usize) {
        self.script().feeds[&stream].1.end();
    }

    /// Says blocks of 100 ms, one every `apart`, and waits until the keeper has dealt with them.
    fn say_all(
        &self,
        capture: &Capture<Fake>,
        stream: usize,
        blocks: RangeInclusive<u64>,
        apart: u64,
    ) {
        for block in blocks {
            self.say(stream, ms(block * apart), ms(100), 0.5);
            self.is_taken(stream);
        }
        drop(capture.0.state());
    }

    /// Waits until nothing is left in a stream's queue.
    fn is_taken(&self, stream: usize) {
        wait("it is taken", || {
            let script = self.script();
            let ring = &script.feeds[&stream].0.0;
            ring.blocks_in.load(Ordering::SeqCst) == ring.blocks_out.load(Ordering::SeqCst)
        });
    }

    fn is_over(&self) -> IsOver {
        let mac = self.clone();
        IsOver(Box::new(move || !mac.script().clings))
    }

    fn is_closed(&self, stream: usize) -> bool {
        self.script().closed.contains(&stream)
    }
}

impl Devices for Fake {
    type Stream = FakeStream;

    fn now(&self) -> At {
        self.script().now
    }

    fn access(&self, side: Side) -> Access {
        let script = self.script();
        script.access.get(&side).copied().unwrap_or(Access::Allowed)
    }

    fn start(&self, side: Side, flow: &Flow) -> Result<(FakeStream, Ear), NoStream> {
        let mut script = self.script();
        let number = script.asked;
        script.asked += 1;
        let rate = if script.rate == 0 {
            DEVICE
        } else {
            script.rate
        };
        let (feed, ear) = queue(rate, flow);
        script.feeds.insert(number, (feed, flow.clone(), rate));
        while script.waits.contains(&side) {
            script = self
                .0
                .1
                .wait(script)
                .unwrap_or_else(PoisonError::into_inner);
        }
        if script.breaks {
            return Err(NoStream::StillRuns("made to fail".into(), self.is_over()));
        }
        Ok((FakeStream(number), ear))
    }

    fn close(&self, stream: &mut FakeStream) -> bool {
        let mut script = self.script();
        script.tries += 1;
        let clings = script.clings || script.hangs == Some(stream.0);
        if !clings {
            script.closed.insert(stream.0);
        }
        !clings
    }

    fn let_go(&self, stream: FakeStream) -> IsOver {
        let (mac, is_over) = (self.clone(), self.is_over());
        IsOver(Box::new(move || {
            mac.script().hangs != Some(stream.0) && is_over.0()
        }))
    }
}

/// Waits for what another thread is about to do.
fn wait(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < Duration::from_secs(10), "never: {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A yes to "Transcribe?": there is no other way to a session.
fn session() -> Session {
    let mut meeting = Meeting::new(Hearing::Words);
    let Some(Do::Show(card)) = meeting.handle(ms(1000), Event::Ask { app: None }).pop() else {
        panic!("a card")
    };
    let yes = Event::Yes {
        card: card.id,
        kind: Kind::Call,
    };
    let orders = meeting.handle(ms(2000), yes);
    let consent = orders.into_iter().find_map(|order| match order {
        Do::Open(consent) => Some(consent),
        _ => None,
    });
    consent.expect("a consent").into_session()
}

struct Rig {
    mac: Fake,
    dictating: Dictating,
    heard: Arc<Mutex<Vec<News>>>,
    capture: Capture<Fake>,
    session: Session,
}

impl Rig {
    fn new() -> Self {
        let mac = Fake::default();
        mac.at(ms(10_000));
        let heard: Arc<Mutex<Vec<News>>> = Arc::default();
        let news = Arc::clone(&heard);
        let dictating = Dictating::default();
        let capture = Capture::looking_every(
            Duration::from_millis(1),
            mac.clone(),
            dictating.clone(),
            move |said| news.lock().unwrap().push(said),
        );
        Rig {
            mac,
            dictating,
            heard,
            capture,
            session: session(),
        }
    }

    /// Asks for a side and waits until its stream is there, as the `stream`th asked for.
    fn open(&mut self, side: Side, stream: usize) {
        self.capture.open(&self.session, side);
        self.is_heard(side, stream);
    }

    /// Waits until a side is listened to on the `stream`th stream asked for.
    fn is_heard(&self, side: Side, stream: usize) {
        wait("the stream opens", || {
            let state = self.capture.0.state();
            let opened = state
                .calls
                .values()
                .filter_map(|call| call.sides.get(&side))
                .any(|start| start.listening.is_some());
            opened && self.mac.script().feeds.contains_key(&stream)
        });
    }

    fn asked(&self, starts: usize) {
        wait("the system is asked", || self.mac.script().asked == starts);
    }

    fn count(&self, side: Side, what: &What) -> usize {
        let heard = self.heard.lock().unwrap();
        let same = heard.iter().filter(|n| n.side == side && n.what == *what);
        same.count()
    }

    /// The sound of a side as it came: when each piece began, and the piece.
    fn sound(&self, side: Side) -> Vec<(At, Vec<i16>)> {
        let heard = self.heard.lock().unwrap();
        let of_side = heard.iter().filter(|n| n.side == side);
        of_side
            .filter_map(|n| match &n.what {
                What::Sound { from, pcm } => Some((*from, pcm.clone())),
                What::Dictated { from, samples } => Some((*from, vec![0; *samples])),
                What::Lost | What::Refused => None,
            })
            .collect()
    }

    /// Where the first silent sample of a side is, and how many of its samples are not silent.
    fn loud(&self, side: Side) -> (Option<usize>, usize) {
        let sound = self.sound(side);
        let all: Vec<i16> = sound.into_iter().flat_map(|(_, pcm)| pcm).collect();
        let first = all.iter().position(|&s| s == 0);
        (first, all.iter().filter(|&&s| s != 0).count())
    }

    fn samples(&self, side: Side) -> usize {
        self.sound(side).iter().map(|(_, pcm)| pcm.len()).sum()
    }

    /// Says these parts on a stream, from `at` ms on, and gives when the last one ends.
    fn say_parts(&self, stream: usize, mut at: u64, parts: &[Part]) -> u64 {
        for part in parts {
            at += part.hole;
            for _ in 0..part.blocks {
                let began = (part.says != Says::Untimed).then_some(ms(at));
                let value = match part.says {
                    Says::Zeros => 0.0,
                    Says::Faint => 1e-6,
                    Says::Sound | Says::Untimed => (at - 9_000) as f32 / 20_000.0,
                };
                // One with no moment comes late, so when it came is no break either.
                let came = at + if began.is_some() { 10 } else { 40 };
                self.mac.say_late(stream, ms(came), began, ms(10), value);
                at += 10;
            }
        }
        at
    }

    /// How many streams were begun, once the keeper has judged all that a stream has said.
    fn starts(&self, stream: usize) -> u64 {
        self.mac.is_taken(stream);
        self.capture.0.state().last
    }

    /// So many blocks of 10 ms of a side are handed on, each sample of sound at the moment that
    /// [`Rig::say_parts`] put in it, as near as the files ask for.
    fn has_in_place(&self, side: Side, blocks: u64) {
        let samples = blocks as usize * 160;
        wait("it is handed on", || self.samples(side) >= samples);
        assert_eq!(self.samples(side), samples);
        let sound = self.sound(side);
        assert!(sound.windows(2).all(|two| two[0].0 <= two[1].0 + SLACK));
        for (from, pcm) in sound {
            for (i, sample) in pcm.into_iter().enumerate().filter(|(_, s)| *s != 0) {
                let said = f64::from(sample) / f64::from(i16::MAX) * 20_000.0 + 9_000.0;
                let is = (from + length_of(i as u64)).as_secs_f64() * 1000.0;
                assert!((is - said).abs() < 61.0, "said at {said}, is at {is}");
            }
        }
    }

    /// Gives a stream this sound in blocks of 512 frames, from `from` on, as the recorder goes on.
    fn say_raw(&mut self, stream: usize, from: At, sound: &[f32]) {
        for (n, block) in sound.chunks(512).enumerate() {
            let began = from + lasting(n * 512, DEVICE);
            let came = began + lasting(block.len(), DEVICE);
            // So late that the microphone's side is read too.
            self.goes(came + LEAD);
            // The lock is let go before `is_taken` takes it.
            {
                let script = self.mac.script();
                script.feeds[&stream].0.put(came, Some(began), block, 1);
            }
            if n % 100 == 0 {
                self.mac.is_taken(stream);
            }
        }
        self.mac.is_taken(stream);
    }

    /// Gives zeros from `from` until `to`, to this stream and to each that is opened after it, whose
    /// first block follows. When each was opened, to 0.1 s.
    fn silent(&mut self, mut stream: usize, mut from: At, to: At) -> Vec<At> {
        let mut opened = Vec::new();
        while from < to {
            let came = from + ms(100);
            self.goes(came);
            let last = self.capture.0.state().last;
            if last > stream as u64 + 1 {
                stream += 1;
                self.is_heard(Side::Them, stream);
                opened.push(from);
            }
            self.mac.say_late(stream, came, Some(from), ms(100), 0.0);
            // One that is opened again meanwhile takes no more.
            wait("it is taken", || {
                let script = self.mac.script();
                let ring = &script.feeds[&stream].0.0;
                let all = ring.blocks_in.load(Ordering::SeqCst);
                let taken = ring.blocks_out.load(Ordering::SeqCst) == all;
                drop(script);
                taken || self.capture.0.state().last > stream as u64 + 1
            });
            from = came;
        }
        opened
    }

    /// The time goes on to this moment, and the recorder with it.
    fn goes(&mut self, to: At) {
        loop {
            let now = self.mac.script().now;
            self.mac.at(to.min(now + ms(4000)));
            self.capture.keep_open(&self.session);
            if now >= to {
                return;
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Says {
    /// Each block says its own moment, so that it can be found where it ends up.
    Sound,
    Zeros,
    /// Sound too faint for the files, where it is zeros.
    Faint,
    /// Sound, and the system does not say when it was captured.
    Untimed,
}

/// Blocks of 10 ms that follow on from each other, after a hole of so many ms.
#[derive(Clone, Copy)]
struct Part {
    hole: u64,
    blocks: u64,
    says: Says,
}

const fn sound(hole: u64, blocks: u64) -> Part {
    let says = Says::Sound;
    Part { hole, blocks, says }
}

const fn zeros(hole: u64, blocks: u64) -> Part {
    let says = Says::Zeros;
    Part { hole, blocks, says }
}

/// A stream that dies: sound, a break, and only zeros for half a second.
const DIES: [Part; 2] = [sound(0, 30), zeros(27, 50)];

/// AC-9, R-7, R-16: after the end a stream gives sound while its start still waits. It counts as
/// open from that block on and the recorder is told to look, it is closed once the start returns,
/// and no frame of it is kept.
#[test]
fn a_stream_that_begins_after_the_end_is_shown_and_closed() {
    let mut rig = Rig::new();
    rig.mac.waits_for(Side::Them);
    rig.capture.open(&rig.session, Side::Them);
    rig.asked(1);
    rig.capture.close(rig.session);
    assert!(!rig.capture.is_open(), "nobody waits for it any more");
    let heard = Arc::clone(&rig.heard);
    let told = || heard.lock().unwrap().len();
    assert_eq!(told(), 0);

    rig.mac.say(0, ms(10_100), ms(100), 0.5);
    assert!(rig.capture.is_open());
    wait("the recorder is told to look", || told() == 1);
    assert!(!rig.mac.is_closed(0), "its start has not returned");
    rig.mac.answer();
    wait("it is closed", || !rig.capture.is_open());
    assert!(rig.mac.is_closed(0));
    let heard = heard.lock().unwrap();
    assert!(heard.iter().all(|n| n.what == What::Lost), "{heard:?}");
}

/// R-7: a stream that the system does not stop is tried again, and counts as open until it has
/// ended after all.
#[test]
fn a_stream_that_does_not_close_stays_open() {
    let mut rig = Rig::new();
    rig.open(Side::Them, 0);
    rig.mac.script().clings = true;
    rig.capture.close(rig.session);
    wait("it is tried", || rig.mac.script().tries == TO_TRY);
    std::thread::sleep(Duration::from_millis(20));
    assert!(rig.capture.is_open());
    rig.mac.script().clings = false;
    wait("it has ended", || !rig.capture.is_open());
}

/// R-7: a start that fails and leaves its stream running is a lost side that can be asked for
/// again, and counts as open until the stream has ended.
#[test]
fn a_failed_start_that_still_runs_stays_open() {
    let mut rig = Rig::new();
    rig.mac.script().clings = true;
    rig.mac.script().breaks = true;
    rig.capture.open(&rig.session, Side::Them);
    wait("it is lost", || rig.count(Side::Them, &What::Lost) == 1);
    assert!(rig.capture.is_open());
    rig.mac.script().breaks = false;
    rig.open(Side::Them, 1);
    rig.mac.script().clings = false;
    rig.capture.close(rig.session);
    wait("both have ended", || !rig.capture.is_open());
}

/// 6.5: a stream with another rate than it says is lost and opened again. After three it is tried
/// once a minute, and the side stays lost until one is right. The other side goes on.
#[test]
fn a_wrong_rate_ends_the_stream_and_is_tried_once_a_minute() {
    let mut rig = Rig::new();
    rig.open(Side::Me, 0);
    for stream in 1..=TO_TRY {
        rig.open(Side::Them, stream);
        // 100 ms of sound every 109 ms, as when 44,100 are taken for 48,000.
        rig.mac.say_all(&rig.capture, stream, 1..=58, 109);
        wait("it is lost", || {
            rig.count(Side::Them, &What::Lost) == stream
        });
        let state = rig.capture.0.state();
        let call = state.calls.values().next().unwrap();
        assert_eq!(call.wrong[&Side::Them].times, stream, "not a full queue");
    }
    let last = |rig: &Rig| rig.capture.0.state().last;
    let before = last(&rig);
    rig.capture.open(&rig.session, Side::Them);
    assert_eq!(last(&rig), before);

    for second in 11..=71 {
        rig.mac.at(ms(second * 1000));
        rig.capture.keep_open(&rig.session);
    }
    let heard = rig.samples(Side::Them);
    rig.open(Side::Them, TO_TRY + 1);
    // Asked for again while it is on trial: it is not replaced.
    rig.capture.open(&rig.session, Side::Them);
    assert_eq!(last(&rig), before + 1);
    rig.mac.say_all(&rig.capture, TO_TRY + 1, 1..=10, 100);
    assert_eq!(rig.samples(Side::Them), heard, "not known to be right yet");
    rig.mac.say_all(&rig.capture, TO_TRY + 1, 11..=30, 100);
    assert!(rig.samples(Side::Them) > heard);
    assert_eq!(rig.count(Side::Me, &What::Lost), 0);
}

/// 6.5: none of what a good stream does makes its rate wrong: blocks that come late, a hole, a
/// stall after which all that waited comes at once, and blocks that are missing.
#[test]
fn a_right_rate_is_left_alone() {
    /// Ten seconds of blocks of 10 ms: when each comes, or that it never does.
    fn check(what: &str, comes: impl Fn(u64) -> Option<u64>) {
        let mut pace = Pace::default();
        for block in 0..1000 {
            if let Some(came) = comes(block) {
                let off = pace.take(ms(came), 480, DEVICE);
                assert_eq!(off, None, "{what}, block {block}");
            }
        }
        assert!(pace.right >= 3, "{what}");
    }
    check("a little late", |b| {
        Some(b * 10 + if b % 7 == 0 { 8 } else { 0 })
    });
    check("a hole", |b| Some(b * 10 + if b > 500 { 900 } else { 0 }));
    check("49 ms late in every other window", |b| {
        Some((b * 10).max(b / 400 * 4000 + 49))
    });
    // The last block before the stall came at 1000 ms, the next ten at 1100.
    check("a stall of 100 ms in every window", |b| {
        let since = b % 210;
        Some(if (101..=110).contains(&since) {
            (b - since + 110) * 10
        } else {
            b * 10
        })
    });
    check("a long stall", |b| {
        Some(if (300..340).contains(&b) {
            3400
        } else {
            b * 10
        })
    });
    check("four missing in every window", |b| {
        (![20, 60, 100, 140].contains(&(b % 200))).then_some(b * 10)
    });
}

/// 6.5: a rate that is wrong for good is found in some seconds, whichever way it is wrong.
#[test]
fn a_wrong_rate_is_found() {
    for (apart, gives) in [(10_884, 44_100.0), (9_188, 52_245.0)] {
        let mut pace = Pace::default();
        let found = (0..1000).find_map(|b| {
            let came = At::from_micros(b * apart);
            pace.take(came, 480, DEVICE).map(|rate| (came, rate))
        });
        let (came, rate) = found.expect("it is found");
        assert!((rate - gives).abs() < 100.0, "{rate}");
        assert!(came < ms(7_000), "{came:?}");
    }
}

/// AC-9, R-16: of two starts of one side, asked for before and after a hang, only the last one's
/// answer is kept, whichever comes first.
#[test]
fn only_the_answer_to_the_last_start_is_kept() {
    let mut rig = Rig::new();
    rig.mac.waits_for(Side::Them);
    rig.capture.open(&rig.session, Side::Them);
    rig.asked(1);
    rig.mac.at(ms(20_000));
    rig.capture.open(&rig.session, Side::Them);
    rig.asked(2);
    rig.mac.answer();
    wait("the first is closed", || rig.mac.is_closed(0));
    wait("the second is there", || {
        rig.mac.script().feeds.contains_key(&1)
    });
    rig.mac.say(1, ms(20_100), ms(100), 0.5);
    wait("the second is heard", || rig.samples(Side::Them) == 1600);
    assert!(!rig.mac.is_closed(1));
}

/// R-16: while a side is still being opened it is not asked for twice.
#[test]
fn a_side_being_opened_is_not_asked_for_again() {
    let mut rig = Rig::new();
    rig.mac.waits_for(Side::Them);
    rig.capture.open(&rig.session, Side::Them);
    rig.asked(1);
    rig.capture.open(&rig.session, Side::Them);
    rig.mac.answer();
    wait("it opens", || !rig.mac.script().feeds.is_empty());
    assert_eq!(rig.capture.0.state().last, 1);
}

/// AC-36, 6.5: a stream that is there but gives nothing is replaced when asked for again.
#[test]
fn a_stuck_stream_is_replaced() {
    let mut rig = Rig::new();
    rig.open(Side::Me, 0);
    rig.open(Side::Me, 1);
    wait("the old one closes", || rig.mac.is_closed(0));
    assert!(!rig.mac.is_closed(1));
    assert_eq!(rig.count(Side::Me, &What::Lost), 0, "nobody lost it");
}

/// AC-9, R-16: with nobody saying to go on the streams close by themselves, also while the system
/// holds another start.
#[test]
fn streams_close_5_seconds_after_the_recorder_was_last_heard_of() {
    let mut rig = Rig::new();
    rig.mac.waits_for(Side::Them);
    rig.open(Side::Me, 0);
    rig.capture.open(&rig.session, Side::Them);
    rig.asked(2);
    rig.mac.at(ms(14_000));
    rig.capture.keep_open(&rig.session);

    rig.mac.at(ms(14_000) + DEADLINE);
    rig.mac.say(0, ms(18_000), ms(100), 0.5);
    wait("it is still heard", || rig.samples(Side::Me) == 1600);
    rig.mac.at(ms(14_001) + DEADLINE);
    wait("it closes", || rig.mac.is_closed(0));
    wait("it says so", || !rig.capture.is_open());
    assert_eq!(rig.count(Side::Me, &What::Lost), 1);
    assert_eq!(rig.count(Side::Them, &What::Lost), 1);
    rig.mac.answer();
}

/// AC-5, R-7: the microphone counts as open from before the system is asked until its stream has
/// really gone, whatever was asked for meanwhile.
#[test]
fn it_is_open_for_as_long_as_the_microphone_may_run() {
    let mut rig = Rig::new();
    assert!(!rig.capture.is_open());
    rig.mac.waits_for(Side::Me);
    rig.capture.open(&rig.session, Side::Me);
    assert!(rig.capture.is_open());
    rig.asked(1);
    rig.capture.close(rig.session);
    assert!(rig.capture.is_open(), "the system has not answered yet");
    rig.mac.answer();
    wait("it is closed", || !rig.capture.is_open());
    assert!(rig.mac.is_closed(0));
}

/// AC-9, R-16: when the capture is dropped, its streams are closed before that returns.
#[test]
fn dropping_it_closes_the_streams() {
    let mut rig = Rig::new();
    rig.open(Side::Me, 0);
    rig.open(Side::Them, 1);
    drop(rig.capture);
    assert!(rig.mac.is_closed(0) && rig.mac.is_closed(1));
}

/// AC-9, R-16: no stream outlives the thread that watches the deadlines, and a later start has a
/// new one.
#[test]
fn a_panic_of_the_keeper_closes_the_streams() {
    let mac = Fake::default();
    let (fails, heard) = (Arc::new(AtomicBool::new(true)), Arc::new(Mutex::new(0)));
    let (failing, hears) = (Arc::clone(&fails), Arc::clone(&heard));
    let every = Duration::from_millis(1);
    let mut capture = Capture::looking_every(every, mac.clone(), Dictating::default(), move |_| {
        assert!(!failing.load(Ordering::SeqCst), "made to fail");
        *hears.lock().unwrap() += 1;
    });
    let session = session();
    capture.open(&session, Side::Them);
    wait("it opens", || mac.script().feeds.contains_key(&0));
    mac.say(0, ms(100), ms(100), 0.5);
    wait("it closes", || mac.is_closed(0) && !capture.is_open());

    fails.store(false, Ordering::SeqCst);
    capture.open(&session, Side::Them);
    wait("it opens again", || mac.script().feeds.contains_key(&1));
    mac.say(1, ms(100), ms(100), 0.5);
    wait("it is heard", || *heard.lock().unwrap() > 0);
}

/// R-7, R-16: the keeper panics while a start still waits, and the meeting ends. When that stream
/// begins all the same, the recorder is told.
#[test]
fn a_late_stream_is_told_after_a_panic_of_the_keeper() {
    let mac = Fake::default();
    mac.at(ms(1000));
    let (fails, heard) = (Arc::new(AtomicBool::new(true)), Arc::new(Mutex::new(0)));
    let (failing, hears) = (Arc::clone(&fails), Arc::clone(&heard));
    let every = Duration::from_millis(1);
    let mut capture = Capture::looking_every(every, mac.clone(), Dictating::default(), move |_| {
        assert!(!failing.load(Ordering::SeqCst), "made to fail");
        *hears.lock().unwrap() += 1;
    });
    let session = session();
    mac.waits_for(Side::Them);
    capture.open(&session, Side::Them);
    wait("the system is asked", || mac.script().asked == 1);
    capture.open(&session, Side::Me);
    wait("it opens", || mac.script().feeds.contains_key(&1));
    mac.say(1, ms(100), ms(100), 0.5);
    wait("only the start that waits is left", || {
        let state = capture.0.state();
        state.streams.len() == 1 && !state.keeper
    });

    fails.store(false, Ordering::SeqCst);
    capture.close(session);
    mac.say(0, ms(1000), ms(100), 0.5);
    wait("it is told", || *heard.lock().unwrap() > 0);
    assert!(capture.is_open());
    mac.answer();
}

/// AC-36, 6.5: a microphone that macOS already refuses is told as refused, and not as lost, which
/// would ask for it again. No stream is begun.
#[test]
fn a_refused_microphone_is_not_a_lost_one() {
    let mut rig = Rig::new();
    rig.mac.says(Side::Me, Access::Refused);
    rig.capture.open(&rig.session, Side::Me);
    wait("it is told", || rig.count(Side::Me, &What::Refused) == 1);
    wait("nothing is open", || !rig.capture.is_open());
    assert_eq!(rig.count(Side::Me, &What::Lost), 0);
    assert_eq!(rig.mac.script().asked, 0);
}

/// AC-36, 6.5: a No to the question about the microphone, which its first stream brings up, is
/// told as refused too. The zeros of before are not handed on, and fill no queue.
#[test]
fn a_no_to_the_question_is_a_refused_microphone() {
    let mut rig = Rig::new();
    rig.mac.says(Side::Me, Access::Asked);
    rig.capture.open(&rig.session, Side::Me);
    wait("it is asked", || rig.mac.script().feeds.contains_key(&0));
    for block in 1..=30 {
        rig.mac.say(0, ms(block * 100), ms(100), 0.0);
        rig.mac.is_taken(0);
    }
    assert!(rig.capture.is_open());
    assert!(rig.heard.lock().unwrap().is_empty());

    rig.mac.says(Side::Me, Access::Refused);
    wait("it is told", || rig.count(Side::Me, &What::Refused) == 1);
    wait("it closes", || {
        rig.mac.is_closed(0) && !rig.capture.is_open()
    });
    assert_eq!(rig.count(Side::Me, &What::Lost), 0);
    assert_eq!(rig.samples(Side::Me), 0);
}

/// 6.5: after a yes to that question the side is asked for again, and its new stream is heard.
#[test]
fn a_yes_to_the_question_opens_the_microphone_again() {
    let mut rig = Rig::new();
    rig.mac.says(Side::Me, Access::Asked);
    rig.capture.open(&rig.session, Side::Me);
    wait("it is asked", || rig.mac.script().feeds.contains_key(&0));
    rig.mac.says(Side::Me, Access::Allowed);
    wait("it is lost", || rig.count(Side::Me, &What::Lost) == 1);
    assert!(rig.mac.is_closed(0));
    rig.open(Side::Me, 1);
    rig.mac.say(1, ms(9_700), ms(100), 0.5);
    wait("it is heard", || rig.samples(Side::Me) == 1600);
}

/// 6.5: the system goes on saying that it asks, after a yes. Real sound shows that there was one:
/// the stream is heard from then on.
#[test]
fn real_sound_is_a_yes_to_the_question() {
    let mut rig = Rig::new();
    rig.mac.says(Side::Me, Access::Asked);
    rig.capture.open(&rig.session, Side::Me);
    wait("it is asked", || rig.mac.script().feeds.contains_key(&0));
    rig.mac.say(0, ms(9_500), ms(100), 0.0);
    rig.mac.is_taken(0);
    rig.mac.say(0, ms(9_600), ms(100), 0.5);
    wait("it is listened to", || {
        let state = rig.capture.0.state();
        let mut calls = state.calls.values();
        calls.any(|call| call.sides[&Side::Me].listening.is_some())
    });
    rig.mac.say(0, ms(9_700), ms(100), 0.5);
    wait("it is heard", || rig.samples(Side::Me) == 1600);
    assert_eq!(rig.loud(Side::Me), (None, 1600));
    assert_eq!(rig.count(Side::Me, &What::Lost), 0);
}

/// AC-9, R-16: the meeting closes with that question still on the screen, and the stream with it.
#[test]
fn a_question_left_open_holds_no_stream() {
    let mut rig = Rig::new();
    rig.mac.says(Side::Me, Access::Asked);
    rig.capture.open(&rig.session, Side::Me);
    wait("it is asked", || rig.mac.script().feeds.contains_key(&0));
    rig.capture.close(rig.session);
    wait("it closes", || {
        rig.mac.is_closed(0) && !rig.capture.is_open()
    });
}

/// AC-36, 6.5: of system sound macOS says neither that it was refused before nor that the answer to
/// its question was No. The side opens and gives zeros, which are handed on as sound: nothing says
/// that it is refused, nor that it is lost.
#[test]
fn refused_system_sound_is_only_zeros() {
    for asks in [false, true] {
        let mut rig = Rig::new();
        rig.mac.says(Side::Them, Access::NotKnown);
        if asks {
            rig.mac.waits_for(Side::Them);
            rig.capture.open(&rig.session, Side::Them);
            rig.asked(1);
            assert!(rig.heard.lock().unwrap().is_empty());
            rig.mac.answer();
            wait("it opens", || {
                let state = rig.capture.0.state();
                let mut calls = state.calls.values();
                calls.any(|call| call.sides[&Side::Them].listening.is_some())
            });
        } else {
            rig.open(Side::Them, 0);
        }
        rig.mac.say(0, ms(10_100), ms(100), 0.0);
        wait("it is handed on", || rig.samples(Side::Them) == 1600);
        assert_eq!(rig.loud(Side::Them), (Some(0), 0));
        assert_eq!(rig.count(Side::Them, &What::Refused), 0);
        assert_eq!(rig.count(Side::Them, &What::Lost), 0);
        assert!(rig.capture.is_open());
    }
}

/// AC-36, 6.5: a queue nobody empties takes no more, and says so; what it took before is whole.
#[test]
fn a_full_queue_ends_the_stream_and_keeps_what_it_had() {
    let flow = Flow::default();
    let (feed, mut ear) = queue(1000, &flow);
    for block in 1..=20 {
        feed.put(ms(block * 100), None, &[0.5; 100], 1);
    }
    assert!(!flow.has_ended());
    feed.put(ms(2100), None, &[0.5; 100], 1);
    assert!(flow.has_ended());
    assert_eq!(ear.next(None), Some(ms(0)));
    // There is room again, but a hole after it: nothing more is taken.
    feed.put(ms(2200), None, &[0.5; 100], 1);
    let mut left = 0;
    while ear.next(None).is_some() {
        left += ear.block.len();
    }
    assert_eq!(left, 1900);
}

/// AC-36, 6.5: another device, at another rate. What came before is handed on, the side is lost,
/// and once open again its sound is at its own moment and of its own length.
#[test]
fn a_side_comes_back_at_another_rate_and_at_the_right_moment() {
    let mut rig = Rig::new();
    rig.open(Side::Them, 0);
    rig.mac.say(0, ms(10_100), ms(100), 0.5);
    rig.mac.end(0);
    wait("it is lost", || rig.count(Side::Them, &What::Lost) == 1);
    wait("the old one closes", || rig.mac.is_closed(0));
    assert_eq!(rig.samples(Side::Them), 1600);

    rig.mac.script().rate = 32_000;
    rig.open(Side::Them, 1);
    rig.mac.say(1, ms(12_600), ms(100), 0.5);
    wait("it is heard", || rig.samples(Side::Them) == 3200);
    let from: Vec<At> = rig
        .sound(Side::Them)
        .iter()
        .map(|(from, _)| *from)
        .collect();
    assert_eq!(from, [ms(10_000), ms(12_500)]);
}

/// AC-36: a hole inside what is taken at once is not closed up: the sound after it keeps its time.
#[test]
fn a_hole_makes_a_new_piece() {
    let flow = Flow::default();
    let (feed, ear) = queue(DEVICE, &flow);
    let mut listening = Listening::new(ear, flow, Side::Them);
    for came in [100, 205, 400] {
        feed.put(ms(came), None, &[0.5; 4800], 1);
    }
    let pieces: Vec<_> = listening
        .pieces(None)
        .into_iter()
        .map(|piece| (piece.from, piece.pcm.len()))
        .collect();
    assert_eq!(pieces, [(ms(0), 3200), (ms(300), 1600)]);
}

/// AC-14, R-23: dictated words are silence on the user's own side, those just before the key and
/// those that came late included, and the other side goes on.
#[test]
fn dictated_words_are_silent_on_his_side_only() {
    let mut rig = Rig::new();
    rig.open(Side::Me, 0);
    rig.open(Side::Them, 1);
    for block in 1..=10 {
        for stream in [0, 1] {
            rig.mac.say(stream, ms(10_000 + block * 100), ms(100), 0.5);
        }
    }
    rig.dictating.start(ms(10_400), Duration::from_secs(300));
    rig.dictating.end(ms(10_500));
    rig.mac.at(ms(12_000));
    wait("all of it is handed on", || {
        rig.samples(Side::Me) == 16_000 && rig.samples(Side::Them) == 16_000
    });
    // Silent from 10.2 s to 10.8 s.
    assert_eq!(rig.loud(Side::Me), (Some(3200), 6400));
    assert_eq!(rig.loud(Side::Them), (None, 16_000));
}

/// AC-14, R-23: a microphone that gives its sound a second late. The dictated words are found by
/// when they were captured, and what was said to the call after them stays.
#[test]
fn dictated_words_that_come_late_are_silent() {
    let mut rig = Rig::new();
    rig.open(Side::Me, 0);
    for block in 0..10 {
        let captured = ms(10_000 + block * 100);
        rig.mac
            .say_late(0, captured + ms(1_100), Some(captured), ms(100), 0.5);
    }
    rig.dictating.start(ms(10_400), Duration::from_secs(300));
    rig.dictating.end(ms(10_500));
    rig.mac.at(ms(13_000));
    wait("all of it is handed on", || rig.samples(Side::Me) == 16_000);
    // Silent from 10.2 s to 10.8 s.
    assert_eq!(rig.loud(Side::Me), (Some(3200), 6400));
}

/// AC-14, R-23: with no moment of capture, or one that cannot be, more is left out: a second after
/// the end of the dictation.
#[test]
fn with_no_moment_of_capture_more_is_silent() {
    // The last one is 2.1 seconds before the first block comes.
    for captured in [None, Some(At::ZERO), Some(ms(17_900))] {
        let mut rig = Rig::new();
        rig.mac.at(ms(20_000));
        rig.open(Side::Me, 0);
        for block in 1..=18 {
            rig.mac
                .say_late(0, ms(20_000 + block * 100), captured, ms(100), 0.5);
        }
        rig.dictating.start(ms(20_400), Duration::from_secs(300));
        rig.dictating.end(ms(20_500));
        rig.mac.at(ms(22_500));
        wait("all of it is handed on", || rig.samples(Side::Me) == 28_800);
        // Silent from 20.2 s to 21.5 s.
        assert_eq!(rig.loud(Side::Me), (Some(3200), 8000));
    }
}

/// AC-36, R-30: the call's stream gives only zeros after a break. With half a second of them it is
/// opened again, and not one block before. No side is told as lost, the microphone goes on, and what
/// is handed on, with none of those zeros, is at its own moment.
#[test]
fn a_call_that_dies_after_a_break_is_opened_again() {
    let mut cases = vec![
        // Another break while the zeros run, and one before they do, which counts from there.
        (80, vec![sound(0, 80), zeros(27, 30), zeros(27, 20)]),
        (
            120,
            vec![sound(0, 50), sound(27, 40), sound(27, 30), zeros(0, 50)],
        ),
    ];
    for hole in [12, 27, 53, 170] {
        let before = vec![sound(0, 50), zeros(0, 1), zeros(hole, 50)];
        let with = vec![sound(0, 50), zeros(hole, 50)];
        let after = vec![sound(0, 50), sound(hole, 50), zeros(0, 50)];
        cases.extend([(51, before), (50, with), (100, after)]);
    }
    for (kept, mut parts) in cases {
        let mut rig = Rig::new();
        rig.open(Side::Me, 0);
        rig.open(Side::Them, 1);
        parts.last_mut().unwrap().blocks -= 1;
        let end = rig.say_parts(1, 10_000, &parts);
        assert_eq!(rig.starts(1), 2, "not yet");
        rig.say_parts(1, end, &[zeros(0, 1)]);
        rig.is_heard(Side::Them, 2);
        wait("the old one closes", || rig.mac.is_closed(1));

        rig.say_parts(2, end + 200, &[sound(0, 20)]);
        rig.has_in_place(Side::Them, kept + 20);
        assert_eq!(rig.starts(2), 3);
        assert_eq!(rig.count(Side::Them, &What::Lost), 0);
        assert_eq!(rig.count(Side::Me, &What::Lost), 0);
        assert!(!rig.mac.is_closed(0) && rig.capture.is_open());
    }
}

/// AC-36, R-30: a stream that lives is left alone and all of it is handed on, whether the keeper
/// reads each block as it comes or all of them late. The microphone's side always is.
#[test]
fn a_side_that_lives_is_not_opened_again() {
    let untimed = Part {
        hole: 0,
        blocks: 1,
        says: Says::Untimed,
    };
    let faint = Part {
        hole: 27,
        blocks: 80,
        says: Says::Faint,
    };
    let cases = [
        (Side::Them, vec![sound(0, 50), sound(27, 80)]),
        (Side::Them, vec![sound(0, 50), faint]),
        (Side::Them, vec![zeros(0, 60), zeros(27, 30), sound(0, 20)]),
        (Side::Them, vec![zeros(0, 60), zeros(27, 40), sound(0, 20)]),
        (Side::Them, vec![sound(0, 50), zeros(0, 80)]),
        // From the first block on, and after breaks no longer than the smallest.
        (Side::Them, vec![zeros(0, 80)]),
        (Side::Them, vec![untimed, zeros(0, 80)]),
        (Side::Them, vec![sound(0, 50), zeros(5, 80)]),
        // The zeros begin too long after the break.
        (Side::Them, vec![sound(0, 20), sound(27, 51), zeros(0, 80)]),
        (Side::Them, vec![sound(0, 50), untimed, zeros(0, 80)]),
        (Side::Me, DIES.to_vec()),
    ];
    for (side, parts) in cases {
        for late in [false, true] {
            let mut rig = Rig::new();
            rig.open(side, 0);
            let keeper_waits = late.then(|| rig.capture.0.state());
            let end = rig.say_parts(0, 10_000, &parts);
            drop(keeper_waits);
            rig.mac.at(ms(end + 1000));
            rig.has_in_place(side, parts.iter().map(|part| part.blocks).sum());
            assert_eq!(rig.starts(0), 1);
            assert_eq!(rig.count(side, &What::Lost), 0);
        }
    }
}

/// AC-36, R-30: at 44.1 kHz a frame of each block waits for the next one. With zeros that begin
/// inside a block and are kept back, every sample is still handed on once and at its moment.
#[test]
fn zeros_kept_back_at_another_rate_lose_no_sample() {
    let flow = Flow::default();
    let (feed, ear) = queue(44_100, &flow);
    let mut listening = Listening::new(ear, flow, Side::Them);
    let mut heard = Vec::new();
    // Blocks of 100 ms: when each begins, and how many of its frames are sound.
    let sound = [(0, 4410), (100, 4410), (227, 2205)];
    let zeros = [(327, 0), (427, 0), (527, 0), (627, 0)];
    for (began, loud) in sound.into_iter().chain(zeros).chain([(727, 4410)]) {
        let mut block = [0.0; 4410];
        block[..loud].fill(0.5);
        feed.put(ms(began + 100), Some(ms(began)), &block, 1);
        for Piece { from, pcm, .. } in listening.pieces(None) {
            let first = pcm.iter().position(|sample| *sample != 0);
            let loud = pcm.iter().filter(|sample| **sample != 0).count();
            heard.push((from, pcm.len(), first, loud));
        }
    }
    // The last sample of the sound inside the block is part sound.
    let whole = |from| (ms(from), 1600, Some(0), 1600);
    let cut = (ms(227), 1600, Some(0), 801);
    let back = (ms(327), 6400 + 1600, Some(6400), 1600);
    assert_eq!(heard, [whole(0), whole(100), cut, back]);
}

/// AC-36, R-30: a keeper that comes late to a stream that seemed dead and speaks again leaves it.
#[test]
fn a_call_that_speaks_again_before_it_is_judged_is_left_alone() {
    let mut rig = Rig::new();
    rig.open(Side::Them, 0);
    let keeper_waits = rig.capture.0.state();
    rig.say_parts(0, 10_000, &DIES);
    rig.say_parts(0, 10_827, &[sound(0, 20)]);
    drop(keeper_waits);
    rig.has_in_place(Side::Them, 100);
    assert_eq!(rig.starts(0), 1);
}

/// AC-36, R-30: at most one new stream every 2 seconds. One that dies sooner waits for its time,
/// and is left alone if it speaks before.
#[test]
fn a_call_that_dies_again_at_once_waits_for_its_turn() {
    for speaks in [false, true] {
        let mut rig = Rig::new();
        rig.open(Side::Them, 0);
        rig.say_parts(0, 10_000, &DIES);
        rig.is_heard(Side::Them, 1);
        let end = rig.say_parts(1, 11_000, &DIES);
        rig.mac.at(ms(11_999));
        rig.say_parts(1, end, &[zeros(0, 1)]);
        assert_eq!(rig.starts(1), 2, "not yet");
        if speaks {
            rig.say_parts(1, end + 10, &[sound(0, 1)]);
            rig.mac.is_taken(1);
            rig.mac.at(ms(12_000));
            rig.say_parts(1, end + 20, &[sound(0, 1)]);
            rig.has_in_place(Side::Them, 30 + 30 + 51 + 2);
            assert_eq!(rig.starts(1), 2);
        } else {
            rig.mac.at(ms(12_000));
            rig.is_heard(Side::Them, 2);
            rig.has_in_place(Side::Them, 30 + 30);
        }
        assert_eq!(rig.count(Side::Them, &What::Lost), 0);
    }
}

/// AC-36, R-7, R-30: streams that do not close never pile up. With one of them the side that dies is
/// lost, with two nothing is opened, so there are three at most. Once they close it is heard again.
#[test]
fn a_call_whose_streams_do_not_close_has_three_at_most() {
    let mut rig = Rig::new();
    rig.mac.script().clings = true;
    rig.open(Side::Them, 0);
    rig.say_parts(0, 10_000, &DIES);
    rig.is_heard(Side::Them, 1);
    rig.mac.at(ms(13_000));
    rig.say_parts(1, 13_000, &DIES);
    wait("it is lost", || rig.count(Side::Them, &What::Lost) == 1);
    assert_eq!(rig.starts(1), 2);
    let ask = |rig: &mut Rig| rig.capture.open(&rig.session, Side::Them);
    for _ in 0..3 {
        ask(&mut rig);
        assert_eq!(rig.starts(1), 2);
    }

    rig.mac.script().clings = false;
    wait("they close", || rig.capture.0.state().streams.is_empty());
    rig.open(Side::Them, 2);
    // One that is there and stuck is replaced, until two do not close.
    rig.mac.script().clings = true;
    rig.open(Side::Them, 3);
    rig.open(Side::Them, 4);
    ask(&mut rig);
    assert_eq!(rig.starts(4), 5);
    assert_eq!(rig.capture.0.state().streams.len(), 3);
    rig.mac.script().clings = false;
}

/// AC-36, R-30: when the new stream does not open, the side is lost like any other.
#[test]
fn a_dead_call_that_does_not_open_again_is_lost() {
    let mut rig = Rig::new();
    rig.open(Side::Them, 0);
    rig.mac.script().breaks = true;
    rig.say_parts(0, 10_000, &DIES);
    wait("it is lost", || rig.count(Side::Them, &What::Lost) == 1);
    rig.asked(2);
}

/// AC-9, R-16, R-30: the meeting closes while the new stream of a dead call is being opened. None is
/// left.
#[test]
fn a_dead_call_being_opened_again_is_closed_with_the_meeting() {
    let mut rig = Rig::new();
    rig.open(Side::Them, 0);
    rig.mac.waits_for(Side::Them);
    rig.say_parts(0, 10_000, &DIES);
    rig.asked(2);
    rig.capture.close(rig.session);
    rig.mac.answer();
    wait("both close", || {
        rig.mac.is_closed(0) && rig.mac.is_closed(1) && !rig.capture.is_open()
    });
}

/// AC-36, R-16, R-30: opening a dead call again is no sign of life of the recorder's, and forgets no
/// wrong rate of before.
#[test]
fn a_dead_call_opened_again_changes_nothing_else() {
    let mut rig = Rig::new();
    rig.open(Side::Them, 0);
    for call in rig.capture.0.state().calls.values_mut() {
        call.wrong.entry(Side::Them).or_default().times = 2;
    }
    rig.mac.at(ms(10_900));
    rig.say_parts(0, 10_000, &DIES);
    rig.is_heard(Side::Them, 1);
    for call in rig.capture.0.state().calls.values() {
        assert_eq!(call.wrong[&Side::Them].times, 2);
    }

    rig.mac.at(ms(10_001) + DEADLINE);
    wait("it closes", || rig.mac.is_closed(1));
}

/// AC-36, R-30: a stream on trial for its rate is not opened again before that is known.
#[test]
fn a_dead_call_on_trial_waits_for_its_rate() {
    let mut rig = Rig::new();
    rig.open(Side::Them, 0);
    for call in rig.capture.0.state().calls.values_mut() {
        call.sides.get_mut(&Side::Them).unwrap().on_trial = true;
    }
    let end = rig.say_parts(0, 10_000, &DIES);
    let end = rig.say_parts(0, end, &[zeros(0, 80)]);
    assert_eq!(rig.starts(0), 1);
    rig.say_parts(0, end, &[zeros(0, 60)]);
    rig.is_heard(Side::Them, 1);
}

/// AC-36, 6.5, R-30: a stream that ends while it seems dead, with few zeros or with enough of them,
/// is lost once and not opened again. So is one that says twice its rate, whose blocks are all
/// apart.
#[test]
fn a_silent_call_that_ends_is_only_lost() {
    for blocks in [30, 60] {
        let mut rig = Rig::new();
        rig.open(Side::Them, 0);
        let keeper_waits = rig.capture.0.state();
        rig.say_parts(0, 10_000, &[sound(0, 50), zeros(27, blocks)]);
        rig.mac.end(0);
        drop(keeper_waits);
        wait("it is lost", || rig.count(Side::Them, &What::Lost) == 1);
        assert_eq!(rig.starts(0), 1);
        rig.has_in_place(Side::Them, 50 + blocks);
        let heard = rig.heard.lock().unwrap();
        assert_eq!(heard.last().unwrap().what, What::Lost, "the zeros first");
    }

    let mut rig = Rig::new();
    rig.open(Side::Them, 0);
    for block in 1..=301 {
        rig.mac.say(0, ms(10_000 + block * 20), ms(10), 0.0);
        rig.mac.is_taken(0);
    }
    wait("it is lost", || rig.count(Side::Them, &What::Lost) == 1);
    let state = rig.capture.0.state();
    assert_eq!(state.last, 1);
    assert_eq!(
        state.calls.values().next().unwrap().wrong[&Side::Them].times,
        1
    );
}

/// AC-36, R-30: the log's line of a dead stream, which the live checks look for. What was not heard
/// counts from the break, however long it was quiet before.
#[test]
fn the_log_says_when_a_dead_call_is_opened_again() {
    let flow = Flow::default();
    let (feed, ear) = queue(1000, &flow);
    let mut listening = Listening::new(ear, flow, Side::Them);
    // Ten quiet minutes, a break of 27 ms, and the zeros of a dead stream.
    for came in (1..=600).map(|second| second * 1000).chain([601_027]) {
        let began = Some(ms(came - 1000));
        feed.put(ms(came), began, &[0.0; 1000], 1);
        listening.pieces(None);
    }
    let died = listening.watch.as_mut().and_then(Watch::died).unwrap();
    assert_eq!(
        died.line(ms(601_100)),
        "meeting: the others' recording went silent after a break of 27 ms at 600000, opening it \
         again at 601100, 1100 ms not heard so far"
    );
}

/// R-7, R-16: the meeting closes before the thread of a new stream has begun. The system is not
/// asked at all: each ask may show the microphone's sign, or the system's question.
#[test]
fn a_start_that_is_closed_before_its_thread_runs_asks_for_nothing() {
    let rig = Rig::new();
    let shared = &rig.capture.0;
    let meeting = rig.session.meeting();
    let new = shared.state().begin(meeting, Side::Me, false);
    shared.state().calls.remove(&meeting);
    let owner = Owner {
        shared: Arc::clone(shared),
        meeting,
        side: new.side,
        number: new.number,
        flow: new.flow,
    };
    owner.run();
    assert_eq!(rig.mac.script().asked, 0);
}

/// AC-36, R-30: a dead call is to be opened again and no thread can start. The side is lost, which
/// the recorder is told, and the keeper does not wait for ever for a lock that it holds itself.
#[test]
fn a_dead_call_that_gets_no_thread_is_lost() {
    // No thread starts with a stack this large. It is set for a process, so this one is alone.
    const STACK: &str = "RUST_MIN_STACK";
    const TOO_LARGE: &str = "1152921504606846976";
    if std::env::var(STACK).as_deref() != Ok(TOO_LARGE) {
        let name = std::thread::current().name().unwrap().to_owned();
        let alone = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", &name, "--test-threads=1"])
            .env(STACK, TOO_LARGE)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&alone.stdout);
        assert!(alone.status.success(), "{said}");
        assert!(said.contains("1 passed"), "{said}");
        return;
    }
    assert!(std::thread::Builder::new().spawn(|| ()).is_err());

    let mac = Fake::default();
    mac.at(ms(1800));
    let heard: Arc<Mutex<Vec<News>>> = Arc::default();
    let news = Arc::clone(&heard);
    // Not a `Capture`: dropping one takes the lock too, so a failure would hang.
    let shared = Arc::new(Shared {
        devices: mac.clone(),
        dictating: Dictating::default(),
        tell: Box::new(move |said| news.lock().unwrap().push(said)),
        every: Duration::from_millis(1),
        state: Mutex::default(),
        changed: Condvar::new(),
    });
    let meeting = session().meeting();
    // A call whose stream broke off for 27 ms and has given only zeros since.
    let flow = shared.state().begin(meeting, Side::Them, false).flow;
    let (feed, ear) = queue(1000, &flow);
    for came in [1000, 1100]
        .into_iter()
        .chain((0..6).map(|b| 1227 + b * 100))
    {
        feed.put(ms(came), Some(ms(came - 100)), &[0.0; 100], 1);
    }
    {
        let mut state = shared.state();
        // Its own thread is not part of this.
        state.streams.clear();
        state.keeper = true;
        let call = state.calls.get_mut(&meeting).unwrap();
        call.lease.renew(ms(1800));
        call.sides.get_mut(&Side::Them).unwrap().listening =
            Some(Listening::new(ear, flow, Side::Them));
    }
    let keeper = Keeper {
        shared: Arc::clone(&shared),
        done: false,
    };
    let small = std::thread::Builder::new().stack_size(1 << 20);
    let runs = small.spawn(move || keeper.run()).unwrap();
    wait("the keeper goes on", || runs.is_finished());
    let state = shared.state();
    assert_eq!(state.last, 2, "it was to be opened again");
    assert!(state.streams.is_empty() && !state.keeper);
    assert_eq!(mac.script().asked, 0);
    let heard = heard.lock().unwrap();
    assert_eq!(heard.last().unwrap().what, What::Lost);
}

/// Sound at [`DEVICE`]: so many frames of a tone, or of exact zeros.
fn raw(parts: &[(usize, bool)]) -> Vec<f32> {
    let parts = parts
        .iter()
        .flat_map(|&(n, loud)| (0..n).map(move |i| (i, loud)));
    let value = |(i, loud)| {
        if loud {
            0.3 * (0.0576 * (i + 1) as f32).sin()
        } else {
            0.0
        }
    };
    parts.map(value).collect()
}

/// Blocks of 512 frames that begin with so many zeros each, as macOS gives a torn call.
fn torn(zeros: usize, blocks: usize) -> Vec<f32> {
    raw(&[(zeros, false), (512 - zeros, true)].repeat(blocks))
}

/// 3.8 ms of zeros in each block.
const TEAR: usize = 182;

/// AC-36, 6.5: the call's sound comes torn, with no break in time: with zeros in every block, many or
/// few, or as single blocks between long zeros. It is opened again with the fifth crumb and not
/// before, no side is told as lost, and all that the torn one gave is handed on.
#[test]
fn a_torn_call_is_opened_again() {
    let far = (57_600 - 512, false);
    let crumbs = [far, (512, true)].repeat(5);
    let cases = [
        (torn(TEAR, 5), torn(TEAR, 1)),
        (torn(72, 5), torn(72, 1)),
        // One every 1.2 s.
        (raw(&crumbs), raw(&[(512, false)])),
    ];
    for (before, fifth) in cases {
        let mut rig = Rig::new();
        rig.open(Side::Them, 0);
        let whole = raw(&[(512 * 40, true)]);
        let begins = ms(10_000) + lasting(whole.len(), DEVICE);
        rig.say_raw(0, ms(10_000), &whole);
        rig.say_raw(0, begins, &before);
        assert_eq!(rig.starts(0), 1, "not yet");
        rig.say_raw(0, begins + lasting(before.len(), DEVICE), &fifth);
        rig.is_heard(Side::Them, 1);
        assert_eq!(rig.starts(0), 2);
        assert_eq!(rig.count(Side::Them, &What::Lost), 0);
        let given = (whole.len() + before.len() + fifth.len()) / 3;
        assert!(rig.samples(Side::Them).abs_diff(given) <= 1);
    }
}

/// AC-36, 6.5: what is not torn is left alone. Neither is the microphone ever opened again for it.
#[test]
fn a_call_with_silences_of_its_own_is_not_torn() {
    let long = |ms: usize, loud| (ms * 48, loud);
    let said = |words: &[(usize, usize)], times: usize| {
        let parts = words
            .iter()
            .flat_map(|&(word, pause)| [long(word, true), long(pause, false)]);
        raw(&parts.collect::<Vec<_>>().repeat(times))
    };
    // The noise of one step of 16 bits, up, down or none.
    let mut seed = 1_u32;
    let noise = (0..DEVICE * 5).map(|_| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((seed >> 16) % 3) as f32 / 32_768.0 - 1.0 / 32_768.0
    });
    let mut begins = said(&[(10, 100)], 5);
    begins.extend(said(&[(300, 100)], 5));
    let cases = [
        ("a tone", Side::Them, raw(&[long(5_000, true)])),
        ("faint noise", Side::Them, noise.collect()),
        (
            "a minute of zeros",
            Side::Them,
            raw(&[long(100, true), long(60_000, false)]),
        ),
        (
            "words through a gate",
            Side::Them,
            said(&[(80, 40), (400, 300), (120, 60), (250, 700), (90, 30)], 5),
        ),
        (
            "very fast ones",
            Side::Them,
            said(&[(50, 10), (60, 20)], 40),
        ),
        ("a click every 1.3 s", Side::Them, said(&[(10, 1290)], 8)),
        ("0.9 ms of zeros", Side::Them, torn(43, 100)),
        // The first of the five has no zeros before it.
        ("the start of a call", Side::Them, begins),
        ("the microphone", Side::Me, torn(TEAR, 100)),
    ];
    for (what, side, sound) in cases {
        let mut rig = Rig::new();
        rig.open(side, 0);
        rig.say_raw(0, ms(10_000), &sound);
        assert_eq!(rig.starts(0), 1, "{what}");
        assert_eq!(rig.count(side, &What::Lost), 0, "{what}");
    }
}

/// AC-36, 6.5: a call that is torn each time it is opened again waits longer each time, a minute at
/// most, and is heard meanwhile. After a minute with none torn the waits begin again.
#[test]
fn a_call_that_is_always_torn_is_opened_ever_less_often() {
    let mut rig = Rig::new();
    rig.open(Side::Them, 0);
    rig.say_raw(0, ms(10_000), &torn(TEAR, 6));
    let mut stream = 0;
    for wait in [4, 8, 16, 32, 60, 60, 0, 4] {
        stream += 1;
        rig.is_heard(Side::Them, stream);
        assert_eq!(rig.starts(stream), stream as u64 + 1);
        let opened = rig.mac.script().now;
        if wait == 0 {
            rig.goes(opened + ms(61_000));
            rig.say_raw(stream, opened + ms(61_000), &torn(TEAR, 6));
            continue;
        }
        rig.say_raw(stream, opened, &torn(TEAR, 6));
        let early = opened + ms(wait * 1000 - 500);
        rig.goes(early);
        let had = rig.samples(Side::Them);
        rig.say_raw(stream, early, &torn(TEAR, 6));
        assert_eq!(rig.starts(stream), stream as u64 + 1, "before {wait} s");
        assert!(rig.samples(Side::Them) > had);
        // A little late: one that is torn all the while has no calm minute.
        rig.goes(opened + ms(wait * 1000 + 100));
    }
    rig.is_heard(Side::Them, stream + 1);
    assert_eq!(rig.count(Side::Them, &What::Lost), 0);
}

/// AC-36, 6.5: a torn call that waits and is whole again meanwhile is left alone.
#[test]
fn a_torn_call_that_mends_is_left_alone() {
    let mut rig = Rig::new();
    rig.open(Side::Them, 0);
    rig.say_raw(0, ms(10_000), &torn(TEAR, 6));
    rig.is_heard(Side::Them, 1);
    rig.say_raw(1, ms(11_000), &torn(TEAR, 6));
    rig.goes(ms(15_000));
    rig.is_heard(Side::Them, 2);
    rig.say_raw(2, ms(15_500), &torn(TEAR, 6));
    let whole = raw(&[(DEVICE as usize * 6, true)]);
    rig.say_raw(2, ms(15_500) + lasting(6 * 512, DEVICE), &whole);
    rig.goes(ms(30_000));
    rig.say_raw(2, ms(30_000), &whole);
    assert_eq!(rig.starts(2), 3);
}

/// AC-36, R-30, 6.5: a call that dies while a torn one would have to wait is opened again 2 seconds
/// after the last time, as any that dies.
#[test]
fn a_torn_call_that_dies_does_not_wait_longer() {
    let mut rig = Rig::new();
    rig.open(Side::Them, 0);
    rig.say_raw(0, ms(10_000), &torn(TEAR, 6));
    rig.is_heard(Side::Them, 1);
    rig.say_raw(1, ms(11_000), &torn(TEAR, 6));
    rig.say_parts(1, 11_500, &DIES);
    rig.goes(ms(12_000));
    assert_eq!(rig.starts(1), 2, "not yet");
    rig.goes(ms(12_500));
    rig.is_heard(Side::Them, 2);
    assert_eq!(rig.count(Side::Them, &What::Lost), 0);
}

/// AC-36, R-7, 6.5: while an earlier stream has not closed a torn one stays, and is not told as lost:
/// it still gives most of the sound. It is opened again once that one closes.
#[test]
fn a_torn_call_stays_while_an_earlier_one_is_open() {
    let mut rig = Rig::new();
    rig.mac.script().clings = true;
    rig.open(Side::Them, 0);
    rig.open(Side::Them, 1);
    rig.say_raw(1, ms(10_000), &torn(TEAR, 6));
    rig.say_raw(1, ms(10_100), &torn(TEAR, 6));
    assert_eq!(rig.starts(1), 2);
    assert_eq!(rig.count(Side::Them, &What::Lost), 0);
    rig.mac.script().clings = false;
    rig.is_heard(Side::Them, 2);
}

/// AC-36, 6.5: ten minutes of a voice, over faint noise or through a gate that leaves exact zeros
/// between the words, are never opened again.
#[test]
fn ten_minutes_of_a_voice_are_never_opened_again() {
    let words = [
        (80, 40),
        (400, 300),
        (120, 60),
        (250, 700),
        (90, 30),
        (180, 90),
    ];
    let gated = words.map(|(word, pause)| [(word * 48, true), (pause * 48, false)]);
    let gated = raw(&gated.concat());
    let voice: Vec<f32> = gated
        .iter()
        .zip(1..)
        .map(|(s, n)| s + 1e-4 * (n as f32).sin())
        .collect();
    assert!(voice.iter().all(|sample| *sample != 0.0));
    for (what, said) in [("over noise", voice), ("through a gate", gated)] {
        let mut rig = Rig::new();
        rig.open(Side::Them, 0);
        let mut at = ms(10_000);
        while at < ms(610_000) {
            rig.say_raw(0, at, &said);
            at += lasting(said.len(), DEVICE);
        }
        assert_eq!(rig.starts(0), 1, "{what}");
        assert_eq!(rig.count(Side::Them, &What::Lost), 0, "{what}");
    }
}

/// AC-36, R-30, 6.5: a call that is torn for 35 seconds and then gives only zeros, while a torn one
/// waits its minute, is opened again as any that dies: with the next break, and without it not.
#[test]
fn a_call_torn_for_long_that_dies_is_opened_again_as_any() {
    let mut rig = Rig::new();
    rig.open(Side::Them, 0);
    rig.say_raw(0, ms(10_000), &torn(TEAR, 6));
    for (stream, wait) in [(1, 4), (2, 8), (3, 16), (4, 32)] {
        rig.is_heard(Side::Them, stream);
        let opened = rig.mac.script().now;
        rig.say_raw(stream, opened, &torn(TEAR, 6));
        rig.goes(opened + ms(wait * 1000));
    }
    rig.is_heard(Side::Them, 5);
    let opened = rig.mac.script().now;
    let long = torn(TEAR, 35 * DEVICE as usize / 512);
    let died = opened + lasting(long.len(), DEVICE);
    rig.say_raw(5, opened, &long);
    let zeros = raw(&[(20 * DEVICE as usize, false)]);
    rig.say_raw(5, died, &zeros);
    assert_eq!(rig.starts(5), 6, "no break yet");
    // Just over the half second that shows it.
    rig.say_raw(5, died + ms(20_027), &zeros[..512 * 47]);
    rig.is_heard(Side::Them, 6);
    assert_eq!(rig.count(Side::Them, &What::Lost), 0);
}

/// A call whose sound is torn at 10 s, and which is opened again at once.
fn opened_for_a_tear() -> (Rig, At, At) {
    let mut rig = Rig::new();
    rig.open(Side::Them, 0);
    let tear = torn(TEAR, 6);
    rig.say_raw(0, ms(10_000), &tear);
    rig.is_heard(Side::Them, 1);
    let opened = rig.mac.script().now;
    (rig, ms(10_000) + lasting(tear.len(), DEVICE), opened)
}

/// Whether these moments are so many seconds after `from`, 0.3 s more for each look at most.
fn come_after(from: At, moments: &[At], seconds: &[u64]) {
    let apart: Vec<_> = std::iter::once(&from)
        .chain(moments)
        .zip(moments)
        .map(|(one, next)| next.saturating_sub(*one))
        .collect();
    let right = |(apart, wait): (&Duration, &u64)| {
        (ms(wait * 1000 - 100)..=ms(wait * 1000 + 300)).contains(apart)
    };
    assert_eq!(apart.len(), seconds.len(), "{apart:?}");
    assert!(apart.iter().zip(seconds).all(right), "{apart:?}");
}

/// AC-36, R-30, 6.5: a call opened in the place of a torn one that gives only zeros from its first
/// block is opened again after 2 seconds, however soon after the torn one it began, and the next
/// after 4. With sound that ends: it dies as any then, 2 seconds after the last time, and zeros with
/// no break are a quiet call.
#[test]
fn a_call_that_is_dead_in_a_torn_ones_place_is_opened_again() {
    for hole in [0, 3, 40] {
        for deaths in [&[2][..], &[2, 4]] {
            let (mut rig, end, opened) = opened_for_a_tear();
            let last: u64 = deaths.iter().sum();
            let from = end + ms(hole);
            let times = rig.silent(1, from, opened + ms(last * 1000 + 500));
            come_after(opened, &times, deaths);
            let stream = deaths.len() + 1;
            let from = rig.mac.script().now.as_millis() as u64;
            let end = rig.say_parts(stream, from, &[sound(0, 50)]);
            rig.mac.is_taken(stream);
            let end = rig.say_parts(stream, end, &[zeros(0, 80)]);
            rig.goes(ms(end + 3_000));
            assert_eq!(rig.starts(stream), stream as u64 + 1, "a quiet call");
            rig.say_parts(stream, end, &DIES);
            rig.is_heard(Side::Them, stream + 1);
            let again = rig.mac.script().now;
            rig.say_parts(stream + 1, end + 2_000, &DIES);
            rig.goes(again + ms(1_900));
            assert_eq!(rig.starts(stream + 1), stream as u64 + 2, "not yet");
            rig.goes(again + ms(2_000));
            rig.is_heard(Side::Them, stream + 2);
            assert_eq!(rig.count(Side::Them, &What::Lost), 0);
        }
    }
}

/// AC-36, 6.5: three minutes in which nobody speaks, after a tear that may be a false one: opened 7
/// times in all, ever less often. The recorder has its frames all the while, so no side is lost.
#[test]
fn a_silent_call_in_a_torn_ones_place_is_opened_ever_less_often() {
    let (mut rig, end, opened) = opened_for_a_tear();
    let times = rig.silent(1, end + ms(40), opened + ms(180_000));
    come_after(opened, &times, &[2, 4, 8, 16, 32, 60]);
    let sound = rig.sound(Side::Them);
    let ends = |(from, pcm): &(At, Vec<i16>)| *from + length_of(pcm.len() as u64);
    let hole = |two: &[(At, Vec<i16>)]| two[1].0.saturating_sub(ends(&two[0]));
    assert!(sound.windows(2).all(|two| hole(two) < ms(1_000)));
    assert!(ends(sound.last().unwrap()) > opened + ms(179_000));
    assert_eq!(rig.count(Side::Them, &What::Lost), 0);
}

/// AC-36, R-30: only zeros from the first block are a quiet call, as ever, on a stream that was not
/// opened in the place of a torn one: after a death like any other, or when the recorder asks.
#[test]
fn a_silent_call_in_no_torn_ones_place_is_left_alone() {
    let mut rig = Rig::new();
    rig.open(Side::Them, 0);
    let end = ms(rig.say_parts(0, 10_000, &DIES));
    rig.is_heard(Side::Them, 1);
    assert!(rig.silent(1, end, end + ms(10_000)).is_empty());

    let (mut rig, end, _) = opened_for_a_tear();
    rig.open(Side::Them, 2);
    assert!(rig.silent(2, end, end + ms(10_000)).is_empty());
}

/// A voice in 16 bits: words of 0.2 s, one every 0.7 s, that fade to exact zeros.
fn voice(pitch: f32, fade: f32, loud: f32, rate: u32) -> Vec<f32> {
    let every = rate as usize * 7 / 10;
    let word: Vec<f32> = (0..every)
        .map(|n| {
            let t = n as f32 / rate as f32;
            let w = std::f32::consts::TAU * pitch * t;
            let sound = w.sin() + 0.5 * (2.0 * w).sin() + 0.3 * (5.0 * w).sin();
            in_16_bits(loud * sound * ((0.2 - t) / fade).min(0.0).exp())
        })
        .collect();
    word.repeat(10)
}

fn in_16_bits(sample: f32) -> f32 {
    (sample * 32_768.0).round() / 32_768.0
}

/// Whether the capture ever finds this sound torn.
fn is_torn(sound: &[f32], rate: u32) -> bool {
    let (feed, mut ear) = queue(rate, &Flow::default());
    let mut watch = Watch::default();
    sound.chunks(512).enumerate().any(|(n, block)| {
        let began = ms(10_000) + lasting(n * 512, rate);
        feed.put(began + lasting(block.len(), rate), Some(began), block, 1);
        let from = ear.next(None).unwrap();
        watch.take(from, &ear);
        watch.torn().is_some()
    })
}

/// AC-36, 6.5: the last steps of a sound that fades in 16 bits have exact zeros between them, and are
/// no crumbs: nobody hears them. A torn voice is found all the same, down to a very quiet one.
#[test]
fn a_sound_that_fades_is_not_torn() {
    for rate in [DEVICE, 16_000] {
        for pitch in [100.0, 150.0, 200.0, 250.0] {
            for fade in [0.003, 0.005, 0.01, 0.02, 0.05] {
                let sound = voice(pitch, fade, 0.2, rate);
                assert!(!is_torn(&sound, rate), "{pitch} Hz, {fade} s, at {rate}");
            }
        }
    }
    let song = (0..DEVICE * 7).map(|n| {
        let t = n as f32 / DEVICE as f32;
        let loud = 0.3 * (1.0 - t / 6.0).max(0.0).powi(3);
        in_16_bits(loud * ((345.6 * t).sin() + 0.4 * (1382.0 * t).sin()))
    });
    assert!(!is_torn(&song.collect::<Vec<_>>(), DEVICE), "a song");

    for (loud, found) in [(0.2, true), (0.02, true), (0.005, true), (0.0005, false)] {
        let mut sound = voice(150.0, 0.01, loud, DEVICE);
        for (_, sample) in sound.iter_mut().enumerate().filter(|(n, _)| n % 512 < TEAR) {
            *sample = 0.0;
        }
        assert_eq!(is_torn(&sound, DEVICE), found, "torn at {loud}");
    }
}

/// AC-36, R-7, 6.5: a call in a torn one's place that gives only zeros may be a quiet one. While the
/// torn one has not closed it is told as lost only after a minute, once, and the recorder opens
/// another. Not if the torn one closes before, or if it is heard.
#[test]
fn a_silent_call_waits_a_minute_for_the_torn_one_to_close() {
    let quiet = || {
        let mut rig = Rig::new();
        rig.open(Side::Them, 0);
        rig.mac.script().hangs = Some(0);
        rig.say_raw(0, ms(10_000), &torn(TEAR, 6));
        rig.is_heard(Side::Them, 1);
        let opened = rig.mac.script().now;
        assert!(rig.silent(1, opened, opened + ms(59_500)).is_empty());
        assert_eq!(rig.count(Side::Them, &What::Lost), 0);
        (rig, opened + ms(59_500))
    };
    let (mut rig, at) = quiet();
    rig.goes(at + ms(700));
    wait("it is lost", || rig.count(Side::Them, &What::Lost) == 1);
    // With two that have not closed the recorder would have to ask again.
    wait("it closes", || rig.capture.0.state().streams.len() == 1);
    rig.open(Side::Them, 2);
    assert!(rig.silent(2, at + ms(700), at + ms(70_000)).is_empty());
    assert_eq!(rig.count(Side::Them, &What::Lost), 1);

    let (mut rig, at) = quiet();
    rig.mac.script().hangs = None;
    rig.is_heard(Side::Them, 2);
    rig.silent(2, at, at + ms(10_000));
    assert_eq!(rig.count(Side::Them, &What::Lost), 0);

    let (mut rig, at) = quiet();
    let end = ms(rig.say_parts(1, at.as_millis() as u64, &[sound(0, 10)]));
    assert!(rig.silent(1, end, end + ms(10_000)).is_empty());
    assert_eq!(rig.count(Side::Them, &What::Lost), 0);
}

/// AC-36, R-30: a call that is quiet at first, has a break before its first sound and then dies is
/// opened again, in the place of a torn one as in any other.
#[test]
fn a_call_that_dies_with_its_first_sound_is_opened_again() {
    let parts = [zeros(0, 20), sound(27, 1), zeros(0, 60)];
    let mut rig = Rig::new();
    rig.open(Side::Them, 0);
    rig.say_parts(0, 10_000, &parts);
    rig.is_heard(Side::Them, 1);

    let (mut rig, end, opened) = opened_for_a_tear();
    rig.say_parts(1, end.as_millis() as u64 + 40, &parts);
    rig.goes(opened + ms(2_000));
    rig.is_heard(Side::Them, 2);
}

/// AC-36, 6.5: a torn stream on trial for its rate is not opened again before that is known.
#[test]
fn a_torn_call_on_trial_waits_for_its_rate() {
    let mut rig = Rig::new();
    rig.open(Side::Them, 0);
    for call in rig.capture.0.state().calls.values_mut() {
        call.sides.get_mut(&Side::Them).unwrap().on_trial = true;
    }
    let mut said = 0;
    while rig.starts(0) == 1 {
        let from = ms(10_000) + lasting(said, DEVICE);
        rig.say_raw(0, from, &torn(TEAR, 1));
        said += 512;
        assert!(said < 3 * DEVICE as usize, "never opened again");
    }
    assert!(lasting(said, DEVICE) >= PACE, "too soon");
}

/// Run by `raw::tests::only_the_calls_side_is_written`, in a process of its own.
#[cfg(feature = "rig")]
#[test]
#[ignore = "raw::tests runs it with a folder in the environment"]
fn a_call_with_both_sides_for_the_raw_sound() {
    let mut rig = Rig::new();
    rig.open(Side::Me, 0);
    rig.open(Side::Them, 1);
    for (at, value) in [(10_010, 1e-7), (10_020, 0.5)] {
        rig.mac.say(0, ms(at), ms(10), 0.25);
        rig.mac.say(1, ms(at), ms(10), value);
    }
    rig.mac.is_taken(1);
    let folder = std::env::var_os("HYPERME_RIG_RAW_CALL").unwrap();
    let file = std::path::Path::new(&folder).join("2.raw");
    drop(rig);
    // Two blocks of 480 samples, and the end.
    wait("it is written", || {
        std::fs::metadata(&file).is_ok_and(|f| f.len() == 2 * (32 + 480 * 4) + 32)
    });
}
