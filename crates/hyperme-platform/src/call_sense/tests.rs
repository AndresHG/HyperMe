//! AC-10 of specs/1293-meetings, the platform's side, on a scripted Mac.

use hyperme_core::call_sense::{AppKey, Since};

use super::*;

const CHROME: &str = "com.google.Chrome";
const PLAYER: &str = "com.example.player";
/// The check of a meeting in these tests, so that they do not wait 2 seconds.
const OFTEN: Duration = Duration::from_millis(20);
/// Longer than several checks: what has not happened by then does not happen.
const QUIET: Duration = Duration::from_millis(200);

fn s(seconds: u64) -> At {
    At::from_secs(seconds)
}

struct Process {
    who: Who,
    uses: Result<Use, Refusal>,
}

#[derive(Default)]
struct State {
    now: At,
    processes: BTreeMap<ObjectId, Process>,
    /// How many of the next readings of the list fail.
    list_fails: usize,
    /// How many of the next tries to listen to the list fail.
    listen_fails: usize,
    /// How many times the list was read, the failed ones too.
    lists: usize,
    listeners: BTreeMap<Option<ObjectId>, Tell>,
    /// How many times each process was listened to.
    listened: BTreeMap<ObjectId, usize>,
    /// macOS sends no notice.
    deaf: bool,
}

/// A Mac that does what its script says. Its clones are the same Mac. Reading the list waits for
/// `gate`, so a test can stop the sensor inside a call.
#[derive(Clone, Default)]
struct Mac {
    state: Arc<Mutex<State>>,
    gate: Arc<Mutex<()>>,
}

struct Listening(Mac, Option<ObjectId>);

impl Drop for Listening {
    fn drop(&mut self) {
        let old = self.0.with(|state| state.listeners.remove(&self.1));
        drop(old);
    }
}

impl AudioProcesses for Mac {
    type Listener = Listening;

    fn now(&self) -> At {
        self.with(|state| state.now)
    }

    fn list(&self) -> Result<Vec<ObjectId>, Refusal> {
        let ids = self.with(|state| {
            state.lists += 1;
            if state.list_fails > 0 {
                state.list_fails -= 1;
                return Err(Refusal::Failed(-1));
            }
            Ok(state.processes.keys().copied().collect())
        })?;
        drop(self.gate.lock().unwrap());
        Ok(ids)
    }

    fn who(&self, process: ObjectId) -> Result<Who, Refusal> {
        self.with(|state| {
            let process = state.processes.get(&process).ok_or(Refusal::Gone)?;
            Ok(process.who.clone())
        })
    }

    fn uses(&self, process: ObjectId) -> Result<Use, Refusal> {
        self.with(|state| state.processes.get(&process).ok_or(Refusal::Gone)?.uses)
    }

    fn listen_to_list(&self, tell: Tell) -> Result<Listening, Refusal> {
        self.with(|state| {
            if state.listen_fails > 0 {
                state.listen_fails -= 1;
                return Err(Refusal::Failed(-1));
            }
            state.listeners.insert(None, tell);
            Ok(())
        })?;
        Ok(Listening(self.clone(), None))
    }

    fn listen_to(&self, process: ObjectId, tell: Tell) -> Result<Listening, Refusal> {
        let old = self.with(|state| {
            *state.listened.entry(process).or_default() += 1;
            state.listeners.insert(Some(process), tell)
        });
        drop(old);
        Ok(Listening(self.clone(), Some(process)))
    }
}

impl Mac {
    /// HyperMe (1), Chrome (2) and a music player (3), all quiet.
    fn quiet() -> Self {
        let mac = Mac::default();
        mac.add(1, "org.hyperme.HyperMe");
        mac.add(2, CHROME);
        mac.add(3, PLAYER);
        mac
    }

    /// The only way to the script: it never gives the lock away, so no line can hold it twice.
    fn with<T>(&self, f: impl FnOnce(&mut State) -> T) -> T {
        f(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn lists(&self) -> usize {
        self.with(|state| state.lists)
    }

    /// Waits until the sensor has read the list once more than `lists` times.
    fn is_read_after(&self, lists: usize) {
        let end = Instant::now() + Duration::from_secs(5);
        while self.lists() == lists {
            assert!(Instant::now() < end, "the sensor reads");
            std::thread::yield_now();
        }
    }

    fn add(&self, id: ObjectId, bundle_id: &str) {
        let who = Who {
            pid: id + 1000,
            bundle_id: Some(bundle_id.to_owned()),
            ours: id == 1,
        };
        let uses = Ok(Use::default());
        self.with(|state| state.processes.insert(id, Process { who, uses }));
    }

    fn set(&self, id: ObjectId, uses: Result<Use, Refusal>) {
        self.with(|state| state.processes.get_mut(&id).unwrap().uses = uses);
    }

    /// Sends the notice as macOS would, unless this Mac is deaf.
    fn notice(&self, notice: Notice) {
        let to = match notice {
            Notice::Process(id) => Some(id),
            _ => None,
        };
        let tell = self.with(|state| state.listeners.get(&to).filter(|_| !state.deaf).cloned());
        if let Some(tell) = tell {
            tell(notice);
        }
    }

    fn uses(&self, id: ObjectId, microphone: bool, sound: bool) {
        self.set(id, Ok(Use { microphone, sound }));
        self.notice(Notice::Process(id));
    }

    fn sense(&self) -> ProcessSense<Mac> {
        ProcessSense::checking_every(self.clone(), OFTEN)
    }
}

type Readings = watch::Receiver<Arc<Reading>>;

/// Waits for a reading that `wanted` accepts.
async fn until(readings: &mut Readings, wanted: impl Fn(&Reading) -> bool) -> Arc<Reading> {
    tokio::time::timeout(Duration::from_secs(5), readings.wait_for(|r| wanted(r)))
        .await
        .expect("the reading comes")
        .expect("the sensor runs")
        .clone()
}

/// An app, and since when it uses the microphone and plays sound.
type InUse = (AppKey, Option<Since>, Option<Since>);

fn in_use(reading: &Reading) -> Option<Vec<InUse>> {
    let Reading::Apps(apps) = reading else {
        return None;
    };
    let used = apps
        .iter()
        .filter(|a| a.microphone.is_some() || a.sound.is_some());
    Some(
        used.map(|a| (a.app.clone(), a.microphone, a.sound))
            .collect(),
    )
}

fn nobody(reading: &Reading) -> bool {
    in_use(reading).is_some_and(|apps| apps.is_empty())
}

fn chrome(reading: &Reading) -> Option<&hyperme_core::call_sense::AppUse> {
    reading.app(&AppKey::Bundle(CHROME.to_owned()))
}

fn chrome_calls(reading: &Reading) -> bool {
    chrome(reading).is_some_and(|c| c.microphone.is_some())
}

/// AC-10, R-11: with its notices cut off, the reading of every 2 seconds says the same as the
/// one by notice, at each step of a call, a song and a program that starts and ends.
#[tokio::test]
async fn the_reading_by_hand_is_the_one_by_notice() {
    let (hears, deaf) = (Mac::quiet(), Mac::quiet());
    deaf.with(|state| state.deaf = true);
    let (by_notice, by_hand) = (hears.sense(), deaf.sense());
    let (mut noticed, mut checked) = (by_notice.subscribe(), by_hand.subscribe());
    let _meeting = by_hand.check_often();
    until(&mut noticed, nobody).await;
    until(&mut checked, nobody).await;

    let steps: [&dyn Fn(&Mac); 6] = [
        &|mac| mac.uses(2, true, false),
        &|mac| mac.uses(2, true, true),
        &|mac| mac.uses(3, false, true),
        &|mac| mac.uses(2, false, false),
        &|mac| {
            mac.add(4, "us.zoom.xos");
            mac.set(
                4,
                Ok(Use {
                    microphone: true,
                    sound: true,
                }),
            );
            mac.notice(Notice::List);
        },
        &|mac| {
            mac.with(|state| state.processes.remove(&4));
            mac.notice(Notice::List);
        },
    ];
    for (step, change) in steps.iter().enumerate() {
        let before = in_use(&noticed.borrow());
        for mac in [&hears, &deaf] {
            mac.with(|state| state.now = s(10 * (step as u64 + 1)));
        }
        // A reading takes its time first. The one under way may have the old time, so the change
        // waits until it is over and another has begun.
        for _ in 0..2 {
            deaf.is_read_after(deaf.lists());
        }
        for mac in [&hears, &deaf] {
            change(mac);
        }
        let said = until(&mut noticed, |r| in_use(r) != before).await;
        until(&mut checked, |r| in_use(r) == in_use(&said)).await;
    }
}

/// AC-10, R-13: when several notices are answered by one reading, an app that has let go of the
/// microphone is told by its own, whichever came first.
#[test]
fn letting_go_is_told_by_the_apps_own_notice() {
    let mac = Mac::quiet();
    let sense = mac.sense();
    let (mut watcher, _messages) = sense.waiting.lock().unwrap().take().unwrap();
    mac.set(
        2,
        Ok(Use {
            microphone: true,
            sound: true,
        }),
    );
    watcher.read(&Heard::default(), false);
    assert!(chrome_calls(watcher.senses.reading()));

    mac.with(|state| state.now = s(60));
    mac.set(2, Ok(Use::default()));
    let mut heard = Heard::default();
    for notice in [Notice::Process(3), Notice::List, Notice::Process(2)] {
        watcher.hear(notice, &mut heard);
    }
    watcher.read(&heard, false);
    let said = chrome(watcher.senses.reading()).expect("its last line");
    assert_eq!(said.released, Some(s(60)));
}

/// AC-10: a process that ends while it is read has let go, the others are still told, and
/// nothing listens to it any more.
#[tokio::test]
async fn a_process_that_goes_away_has_let_go() {
    let mac = Mac::quiet();
    let sense = mac.sense();
    let mut readings = sense.subscribe();
    mac.uses(3, false, true);
    until(&mut readings, |r| in_use(r).is_some_and(|a| a.len() == 1)).await;
    mac.uses(2, true, true);
    until(&mut readings, chrome_calls).await;

    // Still on the list, but gone.
    mac.set(2, Err(Refusal::Gone));
    mac.notice(Notice::Process(2));
    let said = until(&mut readings, |r| !chrome_calls(r)).await;
    let left = in_use(&said).expect("it can read");
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].0, AppKey::Bundle(PLAYER.to_owned()));
    assert!(!mac.with(|state| state.listeners.contains_key(&Some(2))));
}

/// AC-10 and rule 4 of tasks.md: one call that fails changes nothing for whoever reads; one that
/// goes on failing is told as "cannot read", never as "nobody"; and it reads again after.
#[tokio::test]
async fn one_failure_is_not_told_and_a_lasting_one_is() {
    let mac = Mac::quiet();
    let sense = mac.sense();
    let mut readings = sense.subscribe();
    mac.uses(2, true, false);
    let call = until(&mut readings, chrome_calls).await;

    mac.with(|state| state.list_fails = 1);
    mac.uses(3, false, true);
    let next = tokio::time::timeout(Duration::from_secs(5), readings.changed()).await;
    next.expect("a reading").expect("the sensor runs");
    let said = readings.borrow_and_update().clone();
    assert_eq!(
        chrome(&said).expect("still there").microphone,
        chrome(&call).unwrap().microphone
    );

    mac.set(3, Err(Refusal::Failed(-1)));
    mac.notice(Notice::Process(3));
    let next = tokio::time::timeout(Duration::from_secs(5), readings.changed()).await;
    next.expect("a reading").expect("the sensor runs");
    assert!(matches!(
        **readings.borrow_and_update(),
        Reading::Unreadable { .. }
    ));

    mac.uses(3, false, false);
    until(&mut readings, chrome_calls).await;
}

/// AC-10: a sensor that cannot read at rest tries again by itself, although no notice comes, and
/// puts the listeners that were missing in place.
#[tokio::test]
async fn a_failure_at_rest_is_tried_again_without_a_notice() {
    let mac = Mac::quiet();
    // Two tries in each reading: three readings that fail.
    mac.with(|state| state.list_fails = 6);
    let sense = mac.sense();
    let mut readings = sense.subscribe();
    until(&mut readings, nobody).await;
    drop(sense);

    let mac = Mac::quiet();
    mac.with(|state| state.listen_fails = 2);
    let sense = mac.sense();
    let mut readings = sense.subscribe();
    until(&mut readings, nobody).await;
    mac.add(4, "us.zoom.xos");
    mac.notice(Notice::List);
    mac.uses(2, true, false);
    until(&mut readings, chrome_calls).await;
}

/// AC-10: before macOS 14.2 the list never reads, so the tries end, and a good reading in between
/// gives a later failure all of its own.
#[tokio::test]
async fn the_tries_at_rest_end() {
    let mac = Mac::quiet();
    let sense = mac.sense();
    let mut readings = sense.subscribe();
    until(&mut readings, nobody).await;
    for _ in 0..2 {
        let lists = mac.lists();
        mac.with(|state| state.list_fails = usize::MAX);
        mac.notice(Notice::List);
        // The notice's reading and five more, of two tries each.
        let end = Instant::now() + Duration::from_secs(5);
        while mac.lists() < lists + 12 {
            assert!(Instant::now() < end, "it tries again");
            tokio::time::sleep(OFTEN).await;
        }
        // Longer than a sixth wait would be.
        tokio::time::sleep(OFTEN * 40).await;
        assert_eq!(mac.lists(), lists + 12);
        mac.with(|state| state.list_fails = 0);
        mac.notice(Notice::List);
        until(&mut readings, nobody).await;
    }
}

/// AC-10: a process that goes on failing makes the whole unreadable, but the others are listened
/// to, so the next notice of any of them is heard.
#[tokio::test]
async fn one_that_fails_does_not_leave_the_others_unheard() {
    let mac = Mac::quiet();
    mac.set(2, Err(Refusal::Failed(-1)));
    let sense = mac.sense();
    let readings = sense.subscribe();
    let end = Instant::now() + Duration::from_secs(5);
    while !mac.with(|state| state.listeners.contains_key(&Some(3))) {
        assert!(Instant::now() < end, "the player is listened to");
        tokio::time::sleep(OFTEN).await;
    }
    assert!(matches!(**readings.borrow(), Reading::Unreadable { .. }));
}

/// AC-10: HyperMe is on the list itself, so an empty one is a service that is down.
#[tokio::test]
async fn an_empty_list_is_not_nobody() {
    let mac = Mac::quiet();
    let sense = mac.sense();
    let mut readings = sense.subscribe();
    until(&mut readings, nobody).await;
    mac.with(|state| state.processes.clear());
    mac.notice(Notice::List);
    until(&mut readings, |r| matches!(r, Reading::Unreadable { .. })).await;
}

/// AC-10: after the sound service starts again a number may be another process's, so each is
/// asked again who it is, and listened to again.
#[tokio::test]
async fn a_restarted_service_is_read_anew() {
    let mac = Mac::quiet();
    let sense = mac.sense();
    let mut readings = sense.subscribe();
    until(&mut readings, nobody).await;
    mac.add(3, CHROME);
    mac.add(2, PLAYER);
    let listened = || mac.with(|state| state.listened.get(&3).copied());
    let before = listened();
    mac.notice(Notice::Restarted);
    let end = Instant::now() + Duration::from_secs(5);
    while listened() == before {
        assert!(Instant::now() < end, "it listens again");
        std::thread::yield_now();
    }
    mac.set(
        3,
        Ok(Use {
            microphone: true,
            sound: false,
        }),
    );
    // Sent until heard: right after a restart nobody listens for a moment.
    let heard = until(&mut readings, chrome_calls);
    tokio::pin!(heard);
    loop {
        mac.notice(Notice::Process(3));
        tokio::select! {
            _ = &mut heard => break,
            () = tokio::time::sleep(OFTEN) => {}
        }
    }
}

/// AC-10, R-11: it starts with its first reader, reads nothing while nothing changes, reads by
/// itself only while a meeting asks, and leaves HyperMe's own use alone.
#[tokio::test]
async fn it_reads_by_itself_only_during_a_meeting() {
    let mac = Mac::quiet();
    let sense = mac.sense();
    tokio::time::sleep(QUIET).await;
    assert_eq!(mac.lists(), 0);
    assert!(mac.with(|state| state.listeners.is_empty()));

    let mut readings = sense.subscribe();
    until(&mut readings, nobody).await;
    mac.uses(1, true, true);
    tokio::time::sleep(QUIET).await;
    assert_eq!(mac.lists(), 1, "at rest");

    let meeting = sense.check_often();
    let second = sense.check_often();
    drop(second);
    readings.borrow_and_update();
    for _ in 0..3 {
        // Sent although nothing changed.
        let next = tokio::time::timeout(Duration::from_secs(5), readings.changed()).await;
        next.expect("a check").expect("the sensor runs");
    }
    drop(meeting);
    tokio::time::sleep(QUIET).await;
    let lists = mac.lists();
    tokio::time::sleep(QUIET).await;
    assert_eq!(mac.lists(), lists, "after the meeting");
}

/// AC-10: dropped in the middle of a notice, it lets go of every listener, leaves its readers
/// with "cannot read", and a notice that comes later does nothing.
#[tokio::test]
async fn dropped_in_the_middle_of_a_notice() {
    let mac = Mac::quiet();
    let sense = mac.sense();
    let mut readings = sense.subscribe();
    mac.uses(2, true, true);
    until(&mut readings, chrome_calls).await;
    let late: Vec<(Option<ObjectId>, Tell)> =
        mac.with(|state| state.listeners.clone().into_iter().collect());
    assert_eq!(late.len(), 3, "the list, Chrome and the player");

    let gate = mac.gate.lock().unwrap();
    let lists = mac.lists();
    mac.notice(Notice::Process(2));
    mac.is_read_after(lists);
    // It does not wait for the reading that hangs.
    drop(sense);
    drop(gate);
    let end = async { while readings.changed().await.is_ok() {} };
    tokio::time::timeout(Duration::from_secs(5), end)
        .await
        .expect("it ends");
    assert!(matches!(**readings.borrow(), Reading::Unreadable { .. }));
    assert!(mac.with(|state| state.listeners.is_empty()));

    let lists = mac.lists();
    for (id, tell) in late {
        tell(id.map_or(Notice::List, Notice::Process));
    }
    assert_eq!(mac.lists(), lists);
}
