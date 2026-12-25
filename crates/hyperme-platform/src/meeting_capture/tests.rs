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
    refuses: bool,
    /// Each stream gives a block before its start has even returned.
    eager: bool,
    /// The rate of the next stream; 0 is [`DEVICE`].
    rate: u32,
    asked: usize,
    /// The streams by the order in which they were asked for.
    feeds: BTreeMap<usize, (Feed, Ended, u32)>,
    closed: BTreeSet<usize>,
}

#[derive(Clone, Default)]
struct Fake(Arc<(Mutex<Script>, Condvar)>);

struct FakeStream(Fake, usize);

impl Drop for FakeStream {
    fn drop(&mut self) {
        self.0.script().closed.insert(self.1);
    }
}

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

    /// A block of `length` that comes at `came`.
    fn say(&self, stream: usize, came: At, length: Duration, value: f32) {
        let script = self.script();
        let (feed, _, rate) = &script.feeds[&stream];
        let frames = length.as_millis() as usize * *rate as usize / 1000;
        feed.put(came, &vec![value; frames], 1);
    }

    fn end(&self, stream: usize) {
        self.script().feeds[&stream].1.set();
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

    fn start(&self, side: Side, ended: &Ended) -> Result<(FakeStream, Ear), NoStream> {
        let mut script = self.script();
        let number = script.asked;
        script.asked += 1;
        while script.waits.contains(&side) {
            script = self
                .0
                .1
                .wait(script)
                .unwrap_or_else(PoisonError::into_inner);
        }
        if script.refuses {
            return Err(NoStream::Refused);
        }
        let rate = if script.rate == 0 {
            DEVICE
        } else {
            script.rate
        };
        let (feed, ear) = queue(rate, ended);
        if script.eager {
            feed.put(script.now, &[0.5; 4800], 1);
        }
        script.feeds.insert(number, (feed, ended.clone(), rate));
        Ok((FakeStream(self.clone(), number), ear))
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
                What::Lost | What::Refused => None,
            })
            .collect()
    }

    fn samples(&self, side: Side) -> usize {
        self.sound(side).iter().map(|(_, pcm)| pcm.len()).sum()
    }
}

/// AC-9, R-16: a start that the system answers after the end is closed, and no frame of it is
/// kept, though it had given some by then.
#[test]
fn a_late_answer_is_closed_and_nothing_of_it_is_kept() {
    let mut rig = Rig::new();
    rig.mac.script().eager = true;
    rig.mac.waits_for(Side::Them);
    rig.capture.open(&rig.session, Side::Them);
    rig.asked(1);
    rig.capture.close(rig.session);
    assert!(!rig.capture.is_open(), "nobody waits for it any more");
    rig.mac.answer();
    wait("it is closed", || rig.mac.is_closed(0));
    wait("the recorder is told to look again", || {
        rig.heard
            .lock()
            .unwrap()
            .iter()
            .any(|n| n.what == What::Lost)
    });
    let heard = rig.heard.lock().unwrap();
    assert!(heard.iter().all(|n| n.what == What::Lost), "{heard:?}");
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

/// AC-4, R-7: the microphone counts as open from before the system is asked until its stream has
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

/// AC-5: a microphone that macOS refuses is told as refused, and not as lost, which would ask
/// for it again.
#[test]
fn a_refused_microphone_is_not_a_lost_one() {
    let mut rig = Rig::new();
    rig.mac.script().refuses = true;
    rig.capture.open(&rig.session, Side::Me);
    wait("it is told", || rig.count(Side::Me, &What::Refused) == 1);
    wait("nothing is open", || !rig.capture.is_open());
    assert_eq!(rig.count(Side::Me, &What::Lost), 0);
}

/// AC-36, 6.5: a queue nobody empties takes no more, and says so; what it took before is whole.
#[test]
fn a_full_queue_ends_the_stream_and_keeps_what_it_had() {
    let ended = Ended::default();
    let (feed, mut ear) = queue(1000, &ended);
    for block in 1..=20 {
        feed.put(ms(block * 100), &[0.5; 100], 1);
    }
    assert!(!ended.is_set());
    feed.put(ms(2100), &[0.5; 100], 1);
    assert!(ended.is_set());
    assert_eq!(ear.next(None), Some(ms(0)));
    // There is room again, but a hole after it: nothing more is taken.
    feed.put(ms(2200), &[0.5; 100], 1);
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
    let (feed, ear) = queue(DEVICE, &Ended::default());
    let mut listening = Listening {
        ear,
        ended: Ended::default(),
        resampler: Resampler::new(DEVICE, RATE),
    };
    for came in [100, 205, 400] {
        feed.put(ms(came), &[0.5; 4800], 1);
    }
    let pieces: Vec<_> = listening
        .pieces(None)
        .into_iter()
        .map(|(from, pcm)| (from, pcm.len()))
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
    rig.dictating.start(ms(10_400));
    rig.dictating.end(ms(10_500));
    rig.mac.at(ms(12_000));
    wait("all of it is handed on", || {
        rig.samples(Side::Me) == 16_000 && rig.samples(Side::Them) == 16_000
    });
    let loud = |side| {
        let sound = rig.sound(side);
        let all: Vec<i16> = sound.into_iter().flat_map(|(_, pcm)| pcm).collect();
        let first = all.iter().position(|&s| s == 0);
        (first, all.iter().filter(|&&s| s != 0).count())
    };
    // Silent from 10.2 s to 10.8 s.
    assert_eq!(loud(Side::Me), (Some(3200), 6400));
    assert_eq!(loud(Side::Them), (None, 16_000));
}
