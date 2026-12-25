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
        if !script.clings {
            script.closed.insert(stream.0);
        }
        !script.clings
    }

    fn let_go(&self, _: FakeStream) -> IsOver {
        self.is_over()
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
}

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
    let mut listening = Listening::new(ear, flow);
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
