//! No dictation waits behind a task that waits for a store (#1429's rebuild holds it for long).
//! What reads it from an async task waits there, and the runtime goes on: a hosted Mac has 3 cores,
//! so 3 workers, and one of them blocked can stop the timers and connections of all.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use hyperme_core::alerts::PlanTime;
use hyperme_core::dictation::{Engine, Event, Parts, Settings, Status, fixed};
use hyperme_core::traits as t;
use time::UtcOffset;
use tokio::sync::Notify;

use super::tests::{FRI, FixedClock, local, store};
use super::*;

/// How long a test waits for what must not wait: far more than it takes, far less than for ever.
const LONG: Duration = Duration::from_secs(5);

/// A time that is asked for with the store's lock held, and comes only when the test lets it go.
struct Held {
    holds: mpsc::Sender<()>,
    let_go: std::sync::Mutex<mpsc::Receiver<()>>,
}

impl Zone for Held {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::UTC
    }
}

impl PlanTime for Held {
    fn plan_now(&self) -> UtcDateTime {
        let _ = self.holds.send(());
        // An error is the test's end, which lets go too.
        let _ = self.let_go.lock().unwrap().recv();
        local(FRI, 9, 0)
    }
}

/// Holds the store from a thread of its own, as its rebuild does, until what this gives is dropped.
fn hold(store: &Arc<SqliteTaskStore>) -> mpsc::Sender<()> {
    let (holds, held) = mpsc::channel();
    let (keep, let_go) = mpsc::channel();
    let store = store.clone();
    std::thread::spawn(move || {
        let let_go = let_go.into();
        let _ = store.plan_alerts(&Held { holds, let_go });
    });
    held.recv().unwrap();
    keep
}

fn runtime(workers: usize) -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(workers)
        .enable_time()
        .build()
        .unwrap()
}

/// Everything a dictation needs that is not the engine: the words come 120 ms after they are asked
/// for, as the end to end run's stand-in gives them.
struct Fake;

impl t::Microphone for Fake {
    fn start(&mut self) -> Result<(), t::Error> {
        Ok(())
    }
    fn stop(&mut self) {}
}

impl t::SpeechProvider for Fake {
    type Session = Self;
    async fn open(&self) -> Result<Self, t::Error> {
        Ok(Fake)
    }
}

impl t::LiveSession for Fake {
    async fn send_audio(&mut self, _pcm: &[i16]) -> Result<(), t::Error> {
        Ok(())
    }
    async fn finish(self) -> Result<t::Transcript, t::Error> {
        tokio::time::sleep(Duration::from_millis(120)).await;
        Ok(t::Transcript {
            text: "water the plants on friday".to_owned(),
            language: None,
            via: None,
        })
    }
}

impl t::CleanupProvider for Fake {
    async fn warm(&self) -> Result<(), t::Error> {
        Ok(())
    }
    async fn clean(
        &self,
        raw: &str,
        _app: Option<&str>,
        on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), t::Error> {
        on_text(raw);
        Ok(())
    }
}

impl t::TextEditor for Fake {
    async fn edit(
        &self,
        _instruction: &str,
        _selection: &str,
        _app: Option<&str>,
        _on_text: &mut (dyn FnMut(&str) + Send),
    ) -> Result<(), t::Error> {
        unreachable!("no edits here")
    }
}

impl t::Inserter for Fake {
    async fn paste(&mut self, _text: &str) -> Result<(), t::Error> {
        Ok(())
    }
    async fn copy(&mut self, _text: &str) -> Result<(), t::Error> {
        Ok(())
    }
}

impl t::FocusInfo for Fake {
    fn frontmost_app(&self) -> Option<String> {
        None
    }
    fn secure_input(&self) -> bool {
        false
    }
}

impl t::Sounds for Fake {
    fn play(&self, _sound: t::Sound) {}
}

/// History is off.
impl t::History for Fake {
    fn begin(&mut self, _app: Option<&str>) -> Result<t::DictationId, t::Error> {
        Err(t::Error {
            kind: t::ErrorKind::Device,
            message: "no history here".to_owned(),
        })
    }
    fn append(&mut self, _id: t::DictationId, _pcm: &[i16]) -> Result<(), t::Error> {
        Ok(())
    }
    fn done(
        &mut self,
        _id: t::DictationId,
        _text: &str,
        _transcript: &str,
        _language: Option<&str>,
    ) -> Result<(), t::Error> {
        Ok(())
    }
    fn failed(&mut self, _id: t::DictationId, _message: &str) -> Result<(), t::Error> {
        Ok(())
    }
    fn discard(&mut self, _id: t::DictationId) -> Result<(), t::Error> {
        Ok(())
    }
    fn audio(&self, _id: t::DictationId) -> Result<Vec<i16>, t::Error> {
        Ok(Vec::new())
    }
    fn app(&self, _id: t::DictationId) -> Result<Option<String>, t::Error> {
        Ok(None)
    }
    fn replace_text(
        &mut self,
        _id: t::DictationId,
        _text: &str,
        _language: Option<&str>,
    ) -> Result<(), t::Error> {
        Ok(())
    }
}

/// One dictation on 3 workers with the morning card due and the store held, if `holds`: at each
/// change of the panel the alerts ask whether it still is, and the mark on Hyper reads what waits.
/// Whether its text came, and if not, whether it came once the store was let go.
fn dictate(name: &str, holds: bool) -> Result<(), String> {
    let store = store(name);
    let clock = || FixedClock(local(FRI, 9, 0));
    let morning = hyperme_core::config::Config::default().tasks.morning();
    assert!(
        morning_waits(&store, &morning, &DayRules::default(), &clock()),
        "the morning card is due"
    );
    let runtime = runtime(3);
    let held = holds.then(|| hold(&store));

    // As `keep_the_alert`.
    let changed = Arc::new(Notify::new());
    let (asked, changes) = (store.clone(), changed.clone());
    runtime.spawn(async move {
        loop {
            changes.notified().await;
            morning_waits(&asked, &morning, &DayRules::default(), &clock());
        }
    });

    let (events, events_rx) = tokio::sync::mpsc::channel(1024);
    let (status_tx, mut statuses) = tokio::sync::mpsc::unbounded_channel();
    let parts = Parts {
        mic: Fake,
        providers: fixed(Fake, Fake),
        inserter: Fake,
        focus: Fake,
        history: Fake,
        sounds: Fake,
    };
    let settings = Settings::from_config(&hyperme_core::config::Config::default());
    runtime.spawn(Engine::new(parts, settings, status_tx).run(events_rx));

    // As the app that shows each status, and reads the mark as the card gives its place.
    let (text, done) = mpsc::channel();
    let read = store.clone();
    runtime.spawn(async move {
        while let Some(status) = statuses.recv().await {
            changed.notify_one();
            if status == Status::Recording {
                let read = read.clone();
                tokio::spawn(async move {
                    let now = local(FRI, 9, 0);
                    let _ = load_snapshot(&read, &FixedClock(now), &DayRules::default(), now).await;
                });
            }
            if matches!(status, Status::Done { .. }) {
                let _ = text.send(());
            }
        }
    });

    let pressed = Instant::now();
    let key = events.clone();
    runtime.spawn(async move {
        let _ = key.send(Event::KeyDown).await;
        tokio::time::sleep(Duration::from_millis(800)).await;
        let _ = key.send(Event::KeyUp).await;
    });
    // The sound comes from a thread of its own, as the microphone's. The keys' sender outlives the
    // dictation: the engine ends with the last of them.
    let _open = events.clone();
    let sound = std::thread::spawn(move || {
        for _ in 0..80 {
            std::thread::sleep(Duration::from_millis(10));
            let _ = events.try_send(Event::Audio(vec![3; 160]));
        }
    });
    let in_time = done.recv_timeout(LONG).is_ok();
    drop(held);
    sound.join().unwrap();
    if in_time {
        return Ok(());
    }
    let after = done.recv_timeout(LONG).map(|()| pressed.elapsed());
    Err(format!(
        "no text in {LONG:?}; with the store let go: {after:?}"
    ))
}

#[test]
fn a_dictation_with_the_morning_card_due_does_not_wait_for_the_store() {
    assert_eq!(
        dictate("free_dictation", false),
        Ok(()),
        "the store is free"
    );
    assert_eq!(dictate("held_dictation", true), Ok(()), "the store is held");
}

/// Whether, with one worker and `waits` on it, a timer of another task still ends before `held` goes.
pub(crate) fn a_timer_ends_while<H>(held: H, waits: impl FnOnce() + Send + 'static) -> bool {
    let runtime = runtime(1);
    let (ended, end) = mpsc::channel();
    runtime.spawn(async move {
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(10)).await;
            let _ = ended.send(());
        });
        waits();
    });
    let in_time = end.recv_timeout(LONG).is_ok();
    drop(held);
    in_time
}

/// The scheduler plans the alerts and waits for the store, the alerts' own lock in its hand. An
/// answer that waits for that lock waits for the store too, and holds nothing else up.
#[test]
fn an_answer_that_waits_for_the_plan_holds_nothing_up() {
    let store = store("held_answer");
    let alerts = Arc::new(Alerts::new(store.clone()));
    let held = hold(&store);
    let plans = alerts.clone();
    let planner = std::thread::spawn(move || {
        plans.plan(&FixedClock(local(FRI, 9, 0)));
    });
    while alerts.planning_is_free() {
        std::thread::yield_now();
    }
    assert!(a_timer_ends_while(held, move || {
        alerts.left(&[], hyperme_core::alerts::State::Answered, local(FRI, 9, 0));
    }));
    planner.join().unwrap();
}

/// The quick panel opened on To do, and Home shows Today before that look is written down: the
/// second look waits for the first, which waits for the store, and holds nothing else up.
#[test]
fn a_second_look_at_today_holds_nothing_up() {
    let store = store("held_looks");
    let held = hold(&store);
    let (looks, looking) = mpsc::channel();
    let first = std::thread::spawn(move || {
        // As `today_shown`, which needs an app of its own kind.
        let mut reads = lock_reads();
        reads.look();
        looks.send(()).unwrap();
        let now = local(FRI, 9, 0);
        let (today, _) = today_of(&FixedClock(now), &DayRules::default(), now);
        store.mark_seen(today, ms(now))
    });
    looking.recv().unwrap();
    assert!(a_timer_ends_while(held, || lock_reads().look()));
    first.join().unwrap().unwrap();
}
