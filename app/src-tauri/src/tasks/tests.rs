use std::sync::Mutex;

use hyperme_core::scheduler::{Job, JobKind, JobStatus, JobStore, Runner};
use hyperme_core::sync::{Event, EventStore};
use hyperme_core::tasks::{DayRules, NewTask, Source, TaskStore};
use hyperme_platform::task_store::DayCounter;
use time::{Date, Month, SignedDuration, Time, UtcDateTime, UtcOffset};

use super::*;

/// Madrid in November, UTC+1, stopped at one moment.
struct FixedClock(UtcDateTime);

impl hyperme_core::schedule::Zone for FixedClock {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::from_hms(1, 0, 0).unwrap()
    }
}

impl Clock for FixedClock {
    fn now(&self) -> UtcDateTime {
        self.0
    }
    async fn sleep_until(&self, _at: UtcDateTime) {
        std::future::pending::<()>().await
    }
}

#[derive(Default)]
struct FakeUi {
    refreshes: Mutex<usize>,
    cards: Mutex<Vec<(MorningCard, bool)>>,
    nudges: Mutex<Vec<crate::pill::AlertView>>,
    ended: Mutex<Vec<String>>,
    gone: Mutex<Vec<String>>,
    days: Mutex<usize>,
}

impl Ui for Arc<FakeUi> {
    fn day_began(&self) {
        *self.days.lock().unwrap() += 1;
    }
    fn refresh(&self) {
        *self.refreshes.lock().unwrap() += 1;
    }
    fn morning(&self, card: &MorningCard, update: bool) {
        self.cards.lock().unwrap().push((card.clone(), update));
    }
    fn nudge(&self, _id: &str, card: &crate::pill::AlertView) {
        self.nudges.lock().unwrap().push(card.clone());
    }
    fn gone(&self, id: &str) {
        self.gone.lock().unwrap().push(id.to_owned());
    }
    fn sync_ended(&self, job: &str) {
        self.ended.lock().unwrap().push(job.to_owned());
    }
}

type Calls = Arc<Mutex<Vec<(String, Vec<String>)>>>;

/// A syncer that writes one meeting into the cache, or fails.
struct FakeSyncer {
    store: Arc<SqliteTaskStore>,
    feeds: Feeds,
    fail: bool,
    calls: Calls,
}

impl Syncer for FakeSyncer {
    async fn sync(&self, id: &str, allowlist: &[String], now: UtcDateTime) -> Result<(), String> {
        self.calls
            .lock()
            .unwrap()
            .push((id.to_owned(), allowlist.to_vec()));
        if self.fail {
            return Err("no network".into());
        }
        let start = local(FRI, 10, 0);
        let event = Event {
            account: "google:personal".into(),
            id: "e1".into(),
            calendar: None,
            title: "Standup".into(),
            start,
            end: start + SignedDuration::minutes(15),
            all_day: false,
            url: Some("https://meet.example/abc".into()),
            status: None,
            organizer: None,
            attendees: Vec::new(),
            popups: None,
            response: None,
            kind: None,
        };
        self.store.replace(
            "google:personal",
            now - SignedDuration::days(1),
            now + SignedDuration::days(7),
            &[event],
        )
    }
    fn feeds(&self) -> Feeds {
        self.feeds.clone()
    }
}

const THU: u8 = 26;
const FRI: u8 = 27;

fn day(d: u8) -> Date {
    Date::from_calendar_date(2026, Month::November, d).unwrap()
}

fn local(d: u8, h: u8, m: u8) -> UtcDateTime {
    UtcDateTime::new(day(d), Time::from_hms(h, m, 0).unwrap()) - SignedDuration::hours(1)
}

fn store(name: &str) -> Arc<SqliteTaskStore> {
    let dir = std::env::temp_dir().join(format!("hyperme-app-tasks-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("{name}.sqlite3"));
    let _ = std::fs::remove_file(&path);
    Arc::new(SqliteTaskStore::open(&path).unwrap())
}

fn calendar_feeds() -> Feeds {
    Feeds {
        events: vec!["sync:google-calendar".into()],
        mail: vec!["sync:google-gmail".into()],
        ..Feeds::default()
    }
}

struct Setup {
    runner: DailyRunner<FixedClock, FakeSyncer, Arc<FakeUi>>,
    ui: Arc<FakeUi>,
    calls: Calls,
}

fn setup(store: Arc<SqliteTaskStore>, at: UtcDateTime, feeds: Feeds, fail: bool) -> Setup {
    let ui = Arc::new(FakeUi::default());
    let calls = Arc::default();
    Setup {
        runner: DailyRunner {
            store: store.clone(),
            alerts: Arc::new(Alerts::new(store.clone())),
            clock: FixedClock(at),
            rules: DayRules::default(),
            syncer: Arc::new(FakeSyncer {
                store,
                feeds,
                fail,
                calls: Arc::clone(&calls),
            }),
            syncs: Arc::default(),
            ui: ui.clone(),
        },
        ui,
        calls,
    }
}

fn task(title: &str, planned: Date, arrived: Date) -> NewTask {
    NewTask {
        title: title.into(),
        notes: None,
        day: Some(planned),
        due: None,
        source: Source::HyperMe,
        blocked_by: Vec::new(),
        created_at: 0,
        arrived_day: arrived,
        check_date: false,
    }
}

fn job(name: &str, kind: JobKind) -> Job {
    Job::new(
        name,
        kind,
        hyperme_core::schedule::Schedule::EveryWhilePresent { minutes: 30 },
    )
}

fn sync_job() -> Job {
    let mut job = job(
        "sync:google-calendar",
        JobKind::Sync("google-calendar".into()),
    );
    job.allowlist = vec!["list_events".into()];
    job
}

fn block_on<F: Future>(f: F) -> F::Output {
    tauri::async_runtime::block_on(f)
}

/// A sync as the scheduler runs it: its reading, then what the app does with its end.
fn run_sync(s: &mut Setup, job: &Job) -> Result<(), String> {
    let outcome = block_on(s.runner.sync(job));
    block_on(s.runner.synced(job, outcome))
}

/// Spec 1291, AC-6 (section 5): a sync that blocks its thread, as a Keychain question does, holds
/// up neither the scheduler that waits for it nor the end of its time. The next one waits for it
/// all the same, so no more than one thread is ever blocked (review of PR 1339).
#[test]
fn a_sync_that_blocks_its_thread_holds_nothing_up() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};
    #[derive(Default)]
    struct Blocks {
        now: AtomicUsize,
        most: AtomicUsize,
        ended: AtomicUsize,
    }
    impl Syncer for Blocks {
        async fn sync(&self, _: &str, _: &[String], _: UtcDateTime) -> Result<(), String> {
            let now = self.now.fetch_add(1, Ordering::SeqCst) + 1;
            self.most.fetch_max(now, Ordering::SeqCst);
            std::thread::sleep(Duration::from_secs(1));
            self.now.fetch_sub(1, Ordering::SeqCst);
            self.ended.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
        fn feeds(&self) -> Feeds {
            Feeds::default()
        }
    }
    let store = store("sync_blocks");
    let blocks = Arc::new(Blocks::default());
    let runner = DailyRunner {
        store: store.clone(),
        alerts: Arc::new(Alerts::new(store)),
        clock: FixedClock(local(FRI, 9, 0)),
        rules: DayRules::default(),
        syncer: blocks.clone(),
        syncs: Arc::default(),
        ui: Arc::new(FakeUi::default()),
    };
    let began = Instant::now();
    let limit = Duration::from_millis(100);
    let first = runner.sync(&sync_job());
    let ended = block_on(async { tokio::time::timeout(limit, first).await });
    assert!(ended.is_err(), "still running");
    assert!(began.elapsed() < Duration::from_millis(800));
    block_on(runner.sync(&sync_job())).unwrap();
    assert_eq!(blocks.ended.load(Ordering::SeqCst), 2);
    assert_eq!(blocks.most.load(Ordering::SeqCst), 1, "one at a time");
}

/// AC-7 (app half), R-13: the roll-over job rolls yesterday's open task into today with a
/// count of one, and Home reloads Today.
#[test]
fn roll_over_moves_yesterdays_tasks_and_refreshes_home() {
    let store = store("rollover");
    let id = block_on(store.add(task("Call the dentist", day(THU), day(THU)))).unwrap();
    let mut s = setup(store.clone(), local(FRI, 4, 0), Feeds::default(), false);
    block_on(s.runner.run(&job("rollover", JobKind::RollOver))).unwrap();

    let snapshot = block_on(store.snapshot(day(FRI), 0, 0)).unwrap();
    let rolled = snapshot.iter().find(|t| t.id == id).unwrap();
    assert_eq!(rolled.rolled, 1);
    assert_eq!(rolled.day, Some(day(THU)), "original day kept");
    assert_eq!(*s.ui.refreshes.lock().unwrap(), 1);
    // Spec 1293, AC-17: the sound of old meetings is looked at once a day.
    assert_eq!(*s.ui.days.lock().unwrap(), 1);
    // Spec 232, R-17: a job that is not a sync tells Calendar nothing.
    assert!(s.ui.ended.lock().unwrap().is_empty());
}

/// AC-9 (app half), R-17, R-18: the morning card comes from the store before any sync:
/// tasks for today, yesterday's count, and "Updating…" for calendar and mail. The day log
/// records when it showed.
#[test]
fn the_morning_card_shows_before_the_syncs_with_updating_parts() {
    let store = store("morning_pending");
    block_on(store.add(task("Send the report", day(FRI), day(THU)))).unwrap();
    store.count(day(THU), DayCounter::Done, 3).unwrap();
    let at = local(FRI, 7, 40);
    let mut s = setup(store.clone(), at, calendar_feeds(), false);
    block_on(s.runner.run(&job("morning", JobKind::Morning))).unwrap();

    let cards = s.ui.cards.lock().unwrap();
    let (card, update) = &cards[0];
    assert!(!update);
    assert_eq!(card.date, day(FRI));
    assert_eq!(card.meetings, Part::Pending);
    assert_eq!(card.mail_to_answer, Part::Pending);
    assert_eq!(card.top[0].title, "Send the report");
    assert_eq!(card.yesterday.map(|y| y.done), Some(3));
    assert_eq!(store.morning_at(day(FRI)).unwrap(), Some(ms(at)));
    assert_eq!(*s.ui.refreshes.lock().unwrap(), 1);
}

/// R-17: with no calendar or mail connected, those parts are simply empty, never
/// "Updating…"; a day with nothing in the log has no "Yesterday".
#[test]
fn without_connectors_the_card_has_no_updating_parts() {
    let store = store("morning_none");
    let mut s = setup(store, local(FRI, 7, 40), Feeds::default(), false);
    block_on(s.runner.run(&job("morning", JobKind::Morning))).unwrap();
    let cards = s.ui.cards.lock().unwrap();
    assert_eq!(cards[0].0.meetings, Part::Ready(Vec::new()));
    assert_eq!(cards[0].0.mail_to_answer, Part::Ready(0));
    assert_eq!(cards[0].0.yesterday, None);
}

/// 0.3 AC-4, AC-5: with no mail account no mail is pulled, so the card has no mail feed: it
/// shows no mail count, even with threads still stored from before, and the calendar part
/// works as before.
#[test]
fn without_a_mail_feed_the_card_counts_no_mail() {
    use hyperme_core::sync::{MailMeta, MailStore};
    let store = store("morning_no_mail_feed");
    let at = local(FRI, 7, 40);
    store
        .upsert(&[MailMeta {
            account: "google:personal".into(),
            id: "t1".into(),
            subject: "Synthetic".into(),
            sender: hyperme_core::people::Mailbox::parse("a@example.test"),
            snippet: "s".into(),
            received_at: at - SignedDuration::hours(2),
            labels: vec!["INBOX".into()],
            to_answer: true,
        }])
        .unwrap();
    let feeds = Feeds {
        events: vec!["sync:google-calendar".into()],
        mail: Vec::new(),
        ..Feeds::default()
    };
    let mut s = setup(store, at, feeds, false);
    block_on(s.runner.run(&job("morning", JobKind::Morning))).unwrap();
    run_sync(&mut s, &sync_job()).unwrap();
    let cards = s.ui.cards.lock().unwrap();
    assert_eq!(cards[0].0.meetings, Part::Pending);
    assert_eq!(cards[0].0.mail_to_answer, Part::Ready(0));
    assert!(matches!(cards[1].0.meetings, Part::Ready(_)));
    assert_eq!(cards[1].0.mail_to_answer, Part::Ready(0));
}

/// AC-9, R-18: when the calendar sync returns after the card showed, the card is built
/// again with today's meetings in local time, as an update; the sync ran with its own
/// allowlist only.
#[test]
fn a_sync_after_the_card_fills_in_the_meetings() {
    let store = store("morning_fill");
    let at = local(FRI, 7, 40);
    let mut s = setup(store.clone(), at, calendar_feeds(), false);
    block_on(s.runner.run(&job("morning", JobKind::Morning))).unwrap();
    run_sync(&mut s, &sync_job()).unwrap();

    assert_eq!(
        *s.calls.lock().unwrap(),
        [("google-calendar".to_owned(), vec!["list_events".to_owned()])]
    );
    let cards = s.ui.cards.lock().unwrap();
    let (card, update) = &cards[1];
    assert!(update);
    let Part::Ready(meetings) = &card.meetings else {
        panic!("meetings still pending");
    };
    assert_eq!(meetings[0].title, "Standup");
    assert_eq!(meetings[0].start, Time::from_hms(10, 0, 0).unwrap());
    assert_eq!(card.mail_to_answer, Part::Pending, "mail has not synced");
    assert_eq!(*s.ui.refreshes.lock().unwrap(), 2);
    // Spec 232, R-17, R-19: Calendar hears the end of a sync that succeeded; the morning job
    // before it ended nothing.
    assert_eq!(*s.ui.ended.lock().unwrap(), vec![sync_job().name]);
}

/// R-18: a sync the scheduler saved as OK, on an earlier day or before a restart, makes
/// its part ready on the next card.
#[test]
fn a_sync_saved_as_ok_makes_its_part_ready() {
    let store = store("saved_ok");
    let mut saved = sync_job();
    saved.last_status = Some(JobStatus::Ok);
    block_on(store.save_job(&saved)).unwrap();
    let mut s = setup(store, local(FRI, 7, 40), calendar_feeds(), false);
    block_on(s.runner.run(&job("morning", JobKind::Morning))).unwrap();
    let cards = s.ui.cards.lock().unwrap();
    assert_eq!(cards[0].0.meetings, Part::Ready(Vec::new()));
    assert_eq!(cards[0].0.mail_to_answer, Part::Pending);
}

/// R-15, R-21: a sync before any morning card that day updates Home only; no card.
#[test]
fn a_sync_before_the_card_only_refreshes_home() {
    let store = store("sync_first");
    let mut s = setup(store, local(FRI, 5, 0), calendar_feeds(), false);
    run_sync(&mut s, &sync_job()).unwrap();
    assert!(s.ui.cards.lock().unwrap().is_empty());
    assert_eq!(*s.ui.refreshes.lock().unwrap(), 1);
}

/// R-36: a failed sync is returned to the scheduler, which records it and retries; nothing
/// is redrawn.
#[test]
fn a_failed_sync_is_returned_and_redraws_nothing() {
    let store = store("sync_fail");
    let mut s = setup(store, local(FRI, 9, 0), calendar_feeds(), true);
    let result = run_sync(&mut s, &sync_job());
    assert_eq!(result, Err("no network".to_owned()));
    assert_eq!(*s.ui.refreshes.lock().unwrap(), 0);
    // Spec 232, R-17: Calendar hears the end even of a failed sync, so ⌘R is not blocked.
    assert_eq!(*s.ui.ended.lock().unwrap(), vec![sync_job().name]);
}

// --- Home's Today ---

fn meeting(title: &str, start: UtcDateTime, minutes: i64) -> sync::Meeting {
    sync::Meeting {
        id: "e1".into(),
        title: title.into(),
        start,
        end: start + SignedDuration::minutes(minutes),
        account: "google:personal".into(),
        url: Some("https://meet.example/x".into()),
        popups: Vec::new(),
    }
}

/// Owner, 27 November 2026: Home leads with today's meetings in local time; the next one
/// says "in n min" (rounded up), one under way says now, and past ones are marked.
#[test]
fn the_today_block_lists_meetings_with_the_next_one_in_minutes() {
    let now = local(FRI, 9, 48);
    let view = block_on(load_today(
        &store("page_meetings"),
        &FixedClock(now),
        &DayRules::default(),
        now,
    ))
    .unwrap();
    let meetings = [
        meeting("Standup", local(FRI, 9, 0), 15),
        meeting("Review", local(FRI, 9, 40), 30),
        meeting("Planning", local(FRI, 10, 0), 60),
        meeting("1:1", local(FRI, 15, 0), 30),
    ];
    let page = today_page(
        &view,
        &meetings,
        now,
        &FixedClock(now),
        &RowLabels::default(),
    );
    let rows: Vec<(&str, &str, Option<i64>, bool, bool)> = page
        .meetings
        .iter()
        .map(|m| {
            (
                m.title.as_str(),
                m.start.as_str(),
                m.starts_in_min,
                m.now,
                m.past,
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("Standup", "09:00", None, false, true),
            ("Review", "09:40", None, true, false),
            ("Planning", "10:00", Some(12), false, false),
            ("1:1", "15:00", None, false, false),
        ]
    );
    assert_eq!(page.meetings[2].end, "11:00");
    assert_eq!(page.today, "2026-11-27");
    assert_eq!(page.tomorrow, "2026-11-28");
}

/// AC-5, AC-10, R-10, R-11, R-21: lines carry "new" after the morning card until Today is
/// seen, "unblocked" or "blocker dropped", and due marks; a blocked task sits under
/// "Waiting on" with its blocker's title.
#[test]
fn the_today_block_marks_new_unblocked_and_waiting() {
    let store = store("page_marks");
    let ins = block_on(store.add(task("Call the insurance", day(FRI), day(FRI)))).unwrap();
    let mut send = task("Send Ana the numbers", day(FRI), day(FRI));
    send.blocked_by = vec![ins];
    let send = block_on(store.add(send)).unwrap();
    let morning = local(FRI, 7, 40);
    store.mark_morning(day(FRI), ms(morning)).unwrap();
    let mut later = task("Book the room", day(FRI), day(FRI));
    later.created_at = ms(local(FRI, 15, 0));
    block_on(store.add(later)).unwrap();

    let now = local(FRI, 15, 30);
    let clock = FixedClock(now);
    let view = block_on(load_today(&store, &clock, &DayRules::default(), now)).unwrap();
    let page = today_page(&view, &[], now, &clock, &RowLabels::default());
    assert_eq!(page.waiting.len(), 1);
    assert_eq!(page.waiting[0].on, "Call the insurance");
    let book = page
        .lines
        .iter()
        .find(|l| l.title == "Book the room")
        .unwrap();
    assert_eq!(book.marks, ["new"]);
    assert!(page.has_new);

    block_on(act(&store, ins, Act::Drop, day(FRI), ms(now))).unwrap();
    store.mark_seen(day(FRI), ms(now)).unwrap();
    let view = block_on(load_today(&store, &clock, &DayRules::default(), now)).unwrap();
    let page = today_page(&view, &[], now, &clock, &RowLabels::default());
    let unblocked = page.lines.iter().find(|l| l.id == send).unwrap();
    assert_eq!(unblocked.marks, ["blocker dropped"]);
    assert!(!page.has_new, "seen clears new");
    assert!(page.waiting.is_empty());
}

/// R-4, R-29: Home's field adds a task for today, counted as captured; done, drop and
/// tomorrow count in the day log; rename changes the title; an empty title or a past day
/// is refused.
#[test]
fn row_actions_change_the_task_and_count_in_the_day_log() {
    let store = store("acts");
    let now_ms = ms(local(FRI, 11, 0));
    assert!(block_on(add_today(&store, "  ", day(FRI), now_ms)).is_err());
    let a = block_on(add_today(&store, " Call the dentist ", day(FRI), now_ms)).unwrap();
    let b = block_on(add_today(&store, "Pay the bill", day(FRI), now_ms)).unwrap();
    let c = block_on(add_today(&store, "Write the notes", day(FRI), now_ms)).unwrap();
    let d = block_on(add_today(&store, "Old thing", day(FRI), now_ms)).unwrap();

    block_on(act(&store, a, Act::Done, day(FRI), now_ms)).unwrap();
    block_on(act(&store, b, Act::Drop, day(FRI), now_ms)).unwrap();
    block_on(act(&store, c, Act::Tomorrow, day(FRI), now_ms)).unwrap();
    block_on(act(
        &store,
        d,
        Act::Rename("Old thing, renamed".into()),
        day(FRI),
        now_ms,
    ))
    .unwrap();
    assert!(block_on(act(&store, d, Act::Rename(" ".into()), day(FRI), now_ms)).is_err());
    assert!(block_on(act(&store, d, Act::Move(day(THU)), day(FRI), now_ms)).is_err());

    let log = store.day_log(day(FRI)).unwrap();
    assert_eq!(
        (log.captured, log.done, log.dropped, log.moved),
        (4, 1, 1, 1)
    );
    let tasks = block_on(store.snapshot(day(FRI), 0, 0)).unwrap();
    let title = |id| tasks.iter().find(|t| t.id == id).map(|t| t.title.clone());
    assert_eq!(title(a).as_deref(), Some("Call the dentist"));
    assert_eq!(title(d).as_deref(), Some("Old thing, renamed"));
    assert!(title(c).is_none(), "moved to tomorrow, out of today");
}

/// Spec 391, AC-8 and R-18: a task marked done from the quick sheet goes through Home's own
/// action, and ⌘Z there (`undone`) puts it back in today as it was, with the day log's done count
/// taken back; undoing a task that is not done is refused.
#[test]
fn undone_puts_a_done_task_back() {
    let store = store("undone");
    let now_ms = ms(local(FRI, 11, 0));
    let a = block_on(add_today(&store, "Call the dentist", day(FRI), now_ms)).unwrap();
    block_on(act(&store, a, Act::Done, day(FRI), now_ms)).unwrap();
    assert_eq!(store.day_log(day(FRI)).unwrap().done, 1);
    let open = |store: &SqliteTaskStore| {
        block_on(store.open())
            .unwrap()
            .into_iter()
            .any(|t| t.id == a)
    };
    assert!(!open(&store));

    block_on(undo_done(&store, a, day(FRI), |_| day(FRI))).unwrap();
    assert!(open(&store), "back in the open tasks");
    assert_eq!(store.day_log(day(FRI)).unwrap().done, 0);
    let tasks = block_on(store.snapshot(day(FRI), 0, 0)).unwrap();
    let back = tasks.iter().find(|t| t.id == a).expect("still today's");
    assert_eq!(back.title, "Call the dentist");
    assert_eq!(back.day, Some(day(FRI)));

    assert!(
        block_on(undo_done(&store, a, day(FRI), |_| day(FRI))).is_err(),
        "an open task has nothing to undo"
    );
}

/// Spec 391, AC-8 (review of PR 425): ⌘Z after the day turned takes the done count back from
/// the day the task was marked done, not from the new day.
#[test]
fn undone_after_the_day_turned_takes_back_the_day_it_was_done() {
    let store = store("undone_midnight");
    // 03:50 on Friday is still Thursday's day (it starts at 04:00).
    let done_at = local(FRI, 3, 50);
    let a = block_on(add_today(&store, "Send the invoice", day(THU), ms(done_at))).unwrap();
    block_on(act(&store, a, Act::Done, day(THU), ms(done_at))).unwrap();
    // And one done later on Friday, which must stay counted.
    let later = ms(local(FRI, 10, 0));
    let b = block_on(add_today(&store, "Call the bank", day(FRI), later)).unwrap();
    block_on(act(&store, b, Act::Done, day(FRI), later)).unwrap();
    assert_eq!(store.day_log(day(THU)).unwrap().done, 1);
    let day_of = |at_ms: i64| {
        let at = UtcDateTime::UNIX_EPOCH + SignedDuration::milliseconds(at_ms);
        today_of(&FixedClock(at), &DayRules::default(), at).0
    };
    // Undone later, in Friday's day.
    block_on(undo_done(&store, a, day(FRI), day_of)).unwrap();
    assert_eq!(store.day_log(day(THU)).unwrap().done, 0);
    assert_eq!(store.day_log(day(FRI)).unwrap().done, 1);
}

/// Review of PR 446: a done task with no finished time counts back on today.
#[test]
fn a_done_task_without_a_time_counts_back_on_today() {
    assert_eq!(done_day(None, day(FRI), |_| day(THU)), day(FRI));
    assert_eq!(done_day(Some(1), day(FRI), |_| day(THU)), day(THU));
}

/// Review of PR 425: a second Done on the same task (a fast double ↵ in the quick sheet) is
/// refused and counts nothing, and Drop after Done neither; the day log counts one Done.
#[test]
fn done_counts_only_an_open_task() {
    let store = store("done_once");
    let now_ms = ms(local(FRI, 11, 0));
    let a = block_on(add_today(&store, "Call the dentist", day(FRI), now_ms)).unwrap();
    block_on(act(&store, a, Act::Done, day(FRI), now_ms)).unwrap();
    assert!(block_on(act(&store, a, Act::Done, day(FRI), now_ms)).is_err());
    assert!(block_on(act(&store, a, Act::Drop, day(FRI), now_ms)).is_err());
    let log = store.day_log(day(FRI)).unwrap();
    assert_eq!((log.done, log.dropped), (1, 0));
}

/// AC-7 (UI), R-14: keep on a stale task keeps it in today and stops asking.
#[test]
fn keep_stops_asking_about_a_stale_task() {
    let store = store("keep_stale");
    let id = block_on(store.add(task("Renew the passport", day(25), day(25)))).unwrap();
    for _ in 0..3 {
        block_on(store.roll_over(day(FRI))).unwrap();
    }
    let now = local(FRI, 9, 0);
    let clock = FixedClock(now);
    let stale = |store: &SqliteTaskStore| {
        let view = block_on(load_today(store, &clock, &DayRules::default(), now)).unwrap();
        today_page(&view, &[], now, &clock, &RowLabels::default())
            .lines
            .iter()
            .find(|l| l.id == id)
            .unwrap()
            .stale
    };
    assert!(stale(&store));
    block_on(act(&store, id, Act::Keep, day(FRI), ms(now))).unwrap();
    assert!(!stale(&store));
}

#[test]
fn days_from_the_picker_parse() {
    assert_eq!(
        parse_day("2026-11-30"),
        Some(Date::from_calendar_date(2026, Month::November, 30).unwrap())
    );
    assert_eq!(parse_day("2026-02-30"), None);
    assert_eq!(parse_day("monday"), None);
}

/// AC-9, R-18 (the part before the screen): the Morning job, from a store of 10 000 tasks
/// on disk to the card's words, in under 150 ms. Release builds only; run with
/// `cargo test --release -p hyperme-app morning_from_10_000 -- --nocapture` on the Mac and
/// record the numbers in docs/results/.
#[test]
#[cfg_attr(debug_assertions, ignore)]
fn morning_from_10_000_tasks_on_disk_is_well_under_150_ms() {
    let store = store("morning_10k");
    for i in 0..10_000u32 {
        // A spread like a long-used list: most planned on other days, some for today.
        let planned = match i % 10 {
            0 => day(FRI),
            1 => day(THU),
            _ => Date::from_calendar_date(2026, Month::December, 1 + (i % 28) as u8).unwrap(),
        };
        block_on(store.add(task(&format!("Task {i}"), planned, day(THU)))).unwrap();
    }
    let mut runs = Vec::new();
    for _ in 0..21 {
        let mut s = setup(store.clone(), local(FRI, 7, 40), calendar_feeds(), false);
        let started = std::time::Instant::now();
        block_on(s.runner.run(&job("morning", JobKind::Morning))).unwrap();
        let card = s.ui.cards.lock().unwrap()[0].0.clone();
        let view = crate::pill::morning_view(&card);
        runs.push(started.elapsed().as_secs_f64() * 1000.0);
        assert_eq!(view.tasks.len(), 5);
    }
    runs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let (median, max) = (runs[runs.len() / 2], runs[runs.len() - 1]);
    println!("Morning job, 10000 tasks on disk, 21 runs: median {median:.2} ms, max {max:.2} ms");
    assert!(max < 150.0, "the morning job took {max:.2} ms");
}

/// Spec 271, R-6 (spec 92, R-20): "what's on today?" gets the morning card's content at that
/// moment, at any hour, without marking the morning card shown or putting a card up itself.
#[test]
fn the_day_card_is_the_morning_card_now_without_marking_it() {
    let store = store("day_card");
    block_on(store.add(task("Send the report", day(FRI), day(THU)))).unwrap();
    let s = setup(store.clone(), local(FRI, 15, 10), Feeds::default(), false);
    let card = block_on(s.runner.day_card()).unwrap();
    assert_eq!(card.date, day(FRI));
    assert_eq!(card.top[0].title, "Send the report");
    assert_eq!(card.meetings, Part::Ready(Vec::new()));
    assert_eq!(store.morning_at(day(FRI)).unwrap(), None);
    assert!(s.ui.cards.lock().unwrap().is_empty());
}

/// Spec 271, AC-4 (R-6): from 10 000 tasks on disk to the day card's words and the thread that
/// keeps them, in under 150 ms. Release builds only; run with
/// `cargo test --release -p hyperme-app day_question_from_10_000 -- --nocapture` on the Mac.
#[test]
#[cfg_attr(debug_assertions, ignore)]
fn day_question_from_10_000_tasks_is_under_150_ms() {
    use hyperme_platform::history::{ChatSettings, HistorySettings, SqliteHistory};
    let store = store("day_10k");
    for i in 0..10_000u32 {
        let planned = match i % 10 {
            0 => day(FRI),
            1 => day(THU),
            _ => Date::from_calendar_date(2026, Month::December, 1 + (i % 28) as u8).unwrap(),
        };
        block_on(store.add(task(&format!("Task {i}"), planned, day(THU)))).unwrap();
    }
    let dir = std::env::temp_dir().join(format!("hyperme-app-day-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let settings = HistorySettings {
        enabled: true,
        retention: hyperme_core::config::Retention::Days(30),
        size_limit_bytes: 1 << 30,
    };
    let mut history = SqliteHistory::open(
        &dir,
        settings,
        ChatSettings {
            keep: true,
            retention: hyperme_core::config::Retention::Unlimited,
        },
    )
    .unwrap();
    let mut runs = Vec::new();
    for _ in 0..21 {
        let s = setup(store.clone(), local(FRI, 15, 10), calendar_feeds(), false);
        let started = std::time::Instant::now();
        let card = block_on(s.runner.day_card()).unwrap();
        let text = crate::pill::day_view(&card).text();
        let (_, turn) = history.ask(None, "what's on today?", None).unwrap();
        history.answered(turn, &text, None).unwrap();
        runs.push(started.elapsed().as_secs_f64() * 1000.0);
        assert!(text.contains("• Task"));
    }
    runs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let (median, max) = (runs[runs.len() / 2], runs[runs.len() - 1]);
    println!("Day question, 10000 tasks on disk, 21 runs: median {median:.2} ms, max {max:.2} ms");
    assert!(max < 150.0, "the day question took {max:.2} ms");
}

// --- Job failed ---

fn google_with(
    accounts: &[&str],
) -> (
    hyperme_core::registry::Registry,
    hyperme_core::config::Connectors,
) {
    let mut text = hyperme_core::config::DEFAULT_CONFIG.to_owned();
    for label in accounts {
        text.push_str(&format!(
            "\n[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"{label}\"\n"
        ));
    }
    let connectors =
        hyperme_core::config::Config::parse(&text, std::path::Path::new("config.toml"))
            .unwrap()
            .connectors;
    let registry = hyperme_core::connector_settings::registry(None, &connectors).unwrap();
    (registry, connectors)
}

/// A mail server that answers with three synthetic threads, or with a waiting state.
struct FakeMail(Option<hyperme_core::health::ServerState>);

impl hyperme_core::sync::ToolCaller for FakeMail {
    async fn call(
        &self,
        _server: &str,
        _tool: &str,
        _args: serde_json::Value,
    ) -> Result<serde_json::Value, hyperme_core::sync::SyncError> {
        if let Some(state) = self.0 {
            return Err(hyperme_core::sync::SyncError::NeedsUser(state));
        }
        let thread = |id: &str| {
            serde_json::json!({"id": id, "messages": [{"subject": "Synthetic", "sender": "a@example.test",
                "snippet": "s", "internalDate": "1795716000000", "labelIds": ["INBOX"]}]})
        };
        Ok(
            serde_json::json!({"threads": [thread("t1"), thread("t2"), thread("t3")],
            "omittedContent": [{"id": "t4"}]}),
        )
    }
}

/// specs/166 AC-4, AC-13 (app part): a Review or check that gets through stores the threads,
/// counts what was held back and reads "Mail · works, 3 threads"; one the user refused reads
/// "not allowed: mail pulls are skipped"; neither is a job failure (R-16b).
#[test]
fn a_server_pull_reports_its_check_line() {
    use hyperme_core::health::{PullEnd, ServerState};
    use hyperme_core::sync::MailStore;
    let (registry, _) = google_with(&["personal"]);
    let google = registry.get("google").unwrap();
    let gmail = google.server("gmail").unwrap();
    let store = store("server-pull");
    let now = local(27, 9, 0);

    let pulled = block_on(pull_server(
        &FakeMail(None),
        &store,
        google,
        gmail,
        "google:personal",
        now,
    ));
    assert_eq!(pulled.end, PullEnd::Done { held_back: 1 });
    assert!(pulled.failures.is_empty());
    assert_eq!(
        check_line(google, gmail, &pulled),
        "Mail · works, 3 threads"
    );
    assert_eq!(store.all(Some("google:personal")).unwrap().len(), 3);

    let refused = FakeMail(Some(ServerState::NotAllowed));
    let pulled = block_on(pull_server(
        &refused,
        &store,
        google,
        gmail,
        "google:personal",
        now,
    ));
    assert_eq!(pulled.end, PullEnd::NeedsUser(ServerState::NotAllowed));
    assert!(pulled.failures.is_empty(), "never a job failure");
    assert_eq!(
        check_line(google, gmail, &pulled),
        "Mail · not allowed: mail pulls are skipped"
    );
    let waiting = FakeMail(Some(ServerState::NeedsOk));
    let pulled = block_on(pull_server(
        &waiting,
        &store,
        google,
        gmail,
        "google:personal",
        now,
    ));
    assert_eq!(
        check_line(google, gmail, &pulled),
        "Mail · not approved yet: mail pulls wait for your OK"
    );
}

/// A calendar that refuses as withheld any range longer than a day and the day of 28 November,
/// or fails every read when `broken`.
struct WithheldCalendar {
    broken: bool,
}

impl hyperme_core::sync::ToolCaller for WithheldCalendar {
    async fn call(
        &self,
        _: &str,
        _: &str,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, hyperme_core::sync::SyncError> {
        use hyperme_core::sync::SyncError;
        use time::format_description::well_known::Rfc3339;
        if self.broken {
            return Err(SyncError::Failed(
                "list_events answered with an error".into(),
            ));
        }
        let at =
            |key: &str| time::OffsetDateTime::parse(args[key].as_str().unwrap(), &Rfc3339).unwrap();
        let (from, to) = (at("startTime"), at("endTime"));
        if to - from > time::Duration::DAY || from.date().day() == 28 {
            return Err(SyncError::Withheld);
        }
        Ok(serde_json::json!({ "events": [] }))
    }
}

/// Issue #615 (review of PR 616): a calendar pull's refused days come back in `ServerPull`
/// for Home → Calendar's line, and the pull is done; a failed pull brings none, so the last
/// days stay as they were.
#[test]
fn a_calendar_pull_returns_its_withheld_days() {
    use hyperme_core::health::PullEnd;
    let (registry, _) = google_with(&["personal"]);
    let google = registry.get("google").unwrap();
    let calendar = google.server("calendar").unwrap();
    let store = store("withheld-pull");
    let now = local(27, 9, 0);

    let pulled = block_on(pull_server(
        &WithheldCalendar { broken: false },
        &store,
        google,
        calendar,
        "google:personal",
        now,
    ));
    assert_eq!(pulled.end, PullEnd::Done { held_back: 0 });
    let nov = |d: u8| time::Date::from_calendar_date(2026, time::Month::November, d).unwrap();
    assert_eq!(pulled.withheld, Some(vec![nov(28)]));

    let pulled = block_on(pull_server(
        &WithheldCalendar { broken: true },
        &store,
        google,
        calendar,
        "google:personal",
        now,
    ));
    assert_eq!(pulled.withheld, None);
    assert_eq!(pulled.end, PullEnd::Failed);
}

/// A server that answers every read with an insufficient-scope refusal.
struct ScopeRefused;

impl hyperme_core::sync::ToolCaller for ScopeRefused {
    async fn call(
        &self,
        _server: &str,
        _tool: &str,
        _args: serde_json::Value,
    ) -> Result<serde_json::Value, hyperme_core::sync::SyncError> {
        Err(hyperme_core::sync::SyncError::ScopeMissing(
            "insufficient scope".to_owned(),
        ))
    }
}

/// AC-25, R-21a (spec 232; review of PR 555), spec 97 R-16b: a pull the account's grant does not allow is a job
/// failure, so the job-failed alert can fire and Calendar never says "Updated" while every
/// pull fails; the account is not marked for a new sign-in (security review of PR 450).
#[test]
fn a_pull_without_its_scope_is_a_job_failure() {
    use hyperme_core::health::{AccountStatusStore, PullEnd};
    let (registry, _) = google_with(&["personal"]);
    let google = registry.get("google").unwrap();
    let calendar = google.server("calendar").unwrap();
    let store = store("scope-pull");
    let pulled = block_on(pull_server(
        &ScopeRefused,
        &store,
        google,
        calendar,
        "google:personal",
        local(27, 9, 0),
    ));
    assert_eq!(pulled.end, PullEnd::Failed);
    assert_eq!(pulled.failures.len(), 1, "{:?}", pulled.failures);
    assert!(
        pulled.failures[0].contains("could not reach the server"),
        "{:?}",
        pulled.failures
    );
    assert_eq!(store.sign_in_needed("google:personal"), Ok(false));
}

/// specs/166 R-14: the scheduler leaves a server alone while the user checks it.
#[test]
fn a_server_being_checked_is_left_to_the_user() {
    assert!(!Checking::running("google:personal", "gmail"));
    let checking = Checking::start("google:personal", "gmail");
    assert!(Checking::running("google:personal", "gmail"));
    assert!(!Checking::running("google:personal", "calendar"));
    drop(checking);
    assert!(!Checking::running("google:personal", "gmail"));
}

/// specs/166 AC-3, R-8: the "Needs your OK" alert names the service and account, and
/// Review opens the account's page.
#[test]
fn the_needs_ok_alert_names_the_service_and_links_the_account() {
    let (registry, _) = google_with(&["personal"]);
    let google = registry.get("google").unwrap();
    let gmail = google.server("gmail").unwrap();
    let alert = needs_ok_alert(google, gmail, "personal", "google:personal");
    assert_eq!(alert.title, "Needs your OK");
    assert_eq!(
        alert.detail,
        "Google mail wants your OK before HyperMe reads it for personal"
    );
    assert_eq!(alert.action, "Review");
    assert_eq!(
        alert.link.as_deref(),
        Some("hyperme://settings/connectors/google:personal")
    );
}

/// AC-16, R-36: a sync job that failed twice says what it could not reach, and Fix opens
/// the account's page; with two accounts, the connector's.
#[test]
fn a_failed_sync_names_what_it_could_not_reach_and_links_the_fix() {
    let (registry, connectors) = google_with(&["personal"]);
    let alert = failed_alert("sync:google-calendar", &registry, &connectors);
    assert_eq!(alert.title, "Job failed");
    assert_eq!(
        alert.detail,
        "Couldn't reach your Google calendar twice today"
    );
    assert_eq!(alert.action, "Fix");
    assert_eq!(
        alert.link.as_deref(),
        Some("hyperme://settings/connectors/google:personal")
    );

    let (registry, connectors) = google_with(&["personal", "work"]);
    let alert = failed_alert("sync:google-gmail", &registry, &connectors);
    assert_eq!(alert.detail, "Couldn't reach your Google mail twice today");
    assert_eq!(
        alert.link.as_deref(),
        Some("hyperme://settings/connectors/google")
    );
}

/// R-36: a job that is not a sync (roll-over, the morning card) still alerts, with Fix
/// opening Settings.
#[test]
fn another_failed_job_alerts_without_a_link() {
    let (registry, connectors) = google_with(&[]);
    let alert = failed_alert("rollover", &registry, &connectors);
    assert_eq!(alert.detail, "rollover failed twice today");
    assert_eq!(alert.link, None);
}

// --- Nudges ---

fn due_task(title: &str, h: u8, m: u8) -> NewTask {
    NewTask {
        due: Some(hyperme_core::tasks::Due {
            date: day(FRI),
            time: Some(Time::from_hms(h, m, 0).unwrap()),
        }),
        ..task(title, day(FRI), day(FRI))
    }
}

/// AC-10, R-22: the nudge card says what and when, with Join for a meeting's web link and
/// Open Today for a task; a task finished meanwhile shows nothing. Spec 1291, AC-1: at its time it
/// says so, and one missed says when it was due.
#[test]
fn a_nudge_card_says_what_and_when() {
    use hyperme_core::alerts::{ahead_key, join_key, on_time_key};
    let store = store("nudge_card");
    let id = block_on(store.add(due_task("Send the numbers", 16, 0))).unwrap();
    let open = store.open_now().unwrap();
    let (ahead, on_time) = (ahead_key(&open[0]).unwrap(), on_time_key(&open[0]).unwrap());
    let meetings = [meeting("Weekly planning", local(FRI, 10, 30), 30)];
    let card = |key: &str, tasks: &[hyperme_core::tasks::Task], at| {
        nudge_card(key, &meetings, tasks, at, &FixedClock(at))
    };
    let join = card(&join_key(&meetings[0]), &open, local(FRI, 10, 28)).unwrap();
    assert_eq!(join.title, "Weekly planning in 2 min");
    assert_eq!(join.detail, "10:30–11:00");
    assert_eq!(
        (join.action.as_str(), join.link.as_deref()),
        ("Join", Some("https://meet.example/x"))
    );
    let late = card(&join_key(&meetings[0]), &open, local(FRI, 10, 40)).unwrap();
    assert_eq!(late.title, "Weekly planning started at 10:30");

    for (key, at, detail) in [
        (&ahead, local(FRI, 15, 50), "Due at 16:00 · in 10 min"),
        (&on_time, local(FRI, 16, 0), "Due at 16:00 · now"),
        (&on_time, local(FRI, 17, 5), "Due at 16:00"),
        (&on_time, local(28, 9, 0), "Due Fri 27, 16:00"),
    ] {
        let card = card(key, &open, at).unwrap();
        assert_eq!(
            (card.title.as_str(), card.detail.as_str()),
            ("Send the numbers", detail)
        );
        assert_eq!(card.link.as_deref(), Some(TODAY_LINK));
    }

    block_on(store.finish(id, Finish::Done, 0)).unwrap();
    assert_eq!(
        card(&ahead, &store.open_now().unwrap(), local(FRI, 15, 50)),
        None
    );
}

/// AC-10, R-22: the Nudge job shows the card through the UI, with no sound or refresh. Spec 1291,
/// section 5: it is up from then on, so neither another job nor a plan asks for it again.
#[test]
fn the_nudge_job_shows_its_card() {
    let store = store("nudge_job");
    block_on(store.add(due_task("Send the numbers", 16, 0))).unwrap();
    store.plan_alerts(&FixedClock(local(FRI, 9, 0))).unwrap();
    let mut s = setup(store, local(FRI, 15, 50), Feeds::default(), false);
    let nudges = block_on(s.runner.plan_alerts());
    let at: Vec<_> = nudges.iter().map(|n| n.at).collect();
    assert_eq!(at, [local(FRI, 15, 50), local(FRI, 16, 0)]);
    for _ in 0..2 {
        block_on(s.runner.run(&job(&nudges[0].id, JobKind::Nudge))).unwrap();
        assert_eq!(s.ui.nudges.lock().unwrap().len(), 1);
    }
    assert_eq!(s.ui.nudges.lock().unwrap()[0].title, "Send the numbers");
    assert_eq!(block_on(s.runner.plan_alerts()), nudges[1..]);
    assert_eq!(*s.ui.refreshes.lock().unwrap(), 0);
    assert!(s.ui.cards.lock().unwrap().is_empty());
    assert!(s.ui.gone.lock().unwrap().is_empty());
}

/// Spec 1291, AC-1 (R-2), and "costly failure": answered at the first, a to-do is silent at its
/// time, before the plan that writes it and after; let go at the first, it speaks once more.
#[test]
fn how_an_alert_left_decides_the_next() {
    use hyperme_core::alerts::State;
    for (state, left) in [(State::Answered, 0), (State::LetGo, 1)] {
        let store = store(&format!("alert_left_{left}"));
        block_on(store.add(due_task("Send the numbers", 16, 0))).unwrap();
        store.plan_alerts(&FixedClock(local(FRI, 9, 0))).unwrap();
        let mut s = setup(store.clone(), local(FRI, 15, 51), Feeds::default(), false);
        let first = block_on(s.runner.plan_alerts()).remove(0).id;
        block_on(s.runner.run(&job(&first, JobKind::Nudge))).unwrap();
        s.runner.alerts.left(&first, state, local(FRI, 15, 51));
        // The scheduler's own list is still the older one.
        block_on(s.runner.run(&job(&first, JobKind::Nudge))).unwrap();
        assert_eq!(
            s.ui.nudges.lock().unwrap().len(),
            1,
            "it never speaks again"
        );
        assert_eq!(block_on(s.runner.plan_alerts()).len(), left, "{state:?}");
        // After a restart too: it is written down.
        let mut again = setup(store, local(FRI, 15, 52), Feeds::default(), false);
        assert_eq!(
            block_on(again.runner.plan_alerts()).len(),
            left,
            "{state:?}"
        );
    }
}

/// Spec 1291, AC-1, "costly failure" (review of PR 1326): an answer is written when it is given, so
/// a write that comes before the next plan, after the hour or not, cannot lose it; nor a quit.
#[test]
fn an_answer_survives_a_write_before_the_next_plan() {
    use hyperme_core::alerts::State;
    for case in ["a write after the hour", "ticked and undone", "a quit"] {
        let store = store(&format!("alert_answer_{}", case.len()));
        let id = block_on(store.add(due_task("Send the numbers", 16, 0))).unwrap();
        store.plan_alerts(&FixedClock(local(FRI, 9, 0))).unwrap();
        let mut s = setup(store.clone(), local(FRI, 15, 50), Feeds::default(), false);
        let first = block_on(s.runner.plan_alerts()).remove(0).id;
        block_on(s.runner.run(&job(&first, JobKind::Nudge))).unwrap();
        s.runner
            .alerts
            .left(&first, State::Answered, local(FRI, 15, 51));
        let after = match case {
            "a write after the hour" => {
                store.plan_alerts_by(Arc::new(FixedClock(local(FRI, 16, 1))));
                block_on(store.add(due_task("Call the garage", 18, 0))).unwrap();
                local(FRI, 16, 1)
            }
            "ticked and undone" => {
                store.plan_alerts_by(Arc::new(FixedClock(local(FRI, 15, 52))));
                block_on(store.finish(id, Finish::Done, 0)).unwrap();
                block_on(store.reopen(id)).unwrap();
                local(FRI, 15, 52)
            }
            _ => {
                s = setup(store.clone(), local(FRI, 15, 52), Feeds::default(), false);
                local(FRI, 15, 52)
            }
        };
        s.runner.clock = FixedClock(after);
        let task = format!("task:{id}:");
        let open = block_on(s.runner.plan_alerts());
        assert!(
            !open.iter().any(|n| n.id.starts_with(&task)),
            "{case}: {open:?}"
        );
    }
}

/// Spec 1291, slice 1 (review of PR 1326): a card held past its hour says when it was due as it
/// rises, not "now"; one whose to-do was done has nothing to say.
#[test]
fn a_held_alert_is_worded_as_it_rises() {
    let store = store("alert_held");
    let id = block_on(store.add(due_task("Send the numbers", 16, 0))).unwrap();
    store.plan_alerts(&FixedClock(local(FRI, 15, 55))).unwrap();
    let mut s = setup(store.clone(), local(FRI, 16, 0), Feeds::default(), false);
    let key = block_on(s.runner.plan_alerts()).remove(0).id;
    block_on(s.runner.run(&job(&key, JobKind::Nudge))).unwrap();
    assert_eq!(s.ui.nudges.lock().unwrap()[0].detail, "Due at 16:00 · now");
    let late = FixedClock(local(FRI, 17, 5));
    assert_eq!(
        s.runner.alerts.card(&key, &late).unwrap().detail,
        "Due at 16:00"
    );
    block_on(store.finish(id, Finish::Done, 0)).unwrap();
    block_on(s.runner.plan_alerts());
    assert_eq!(s.runner.alerts.card(&key, &late), None);
}

/// Spec 1291, AC-5 (R-16): a to-do done with its card up takes the card away, once, and nothing
/// is left to come; undone, only its time is.
#[test]
fn a_closed_todo_takes_its_card() {
    let store = store("alert_gone");
    let id = block_on(store.add(due_task("Send the numbers", 16, 0))).unwrap();
    store.plan_alerts(&FixedClock(local(FRI, 9, 0))).unwrap();
    let mut s = setup(store.clone(), local(FRI, 15, 51), Feeds::default(), false);
    let first = block_on(s.runner.plan_alerts()).remove(0).id;
    block_on(s.runner.run(&job(&first, JobKind::Nudge))).unwrap();
    block_on(store.finish(id, Finish::Done, 0)).unwrap();
    for _ in 0..2 {
        assert!(block_on(s.runner.plan_alerts()).is_empty());
        assert_eq!(s.ui.gone.lock().unwrap().join(","), first);
    }
    block_on(store.reopen(id)).unwrap();
    let back = block_on(s.runner.plan_alerts());
    assert_eq!(
        back.iter().map(|n| n.at).collect::<Vec<_>>(),
        [local(FRI, 16, 0)]
    );
}

/// Spec 1291, AC-5, "When something fails": with the store failing, an alert planned before still
/// rises with its title and time, an answer still silences the next one, and once the store works
/// again the answer is written.
#[cfg(feature = "rig")]
#[test]
fn alerts_rise_from_memory_while_the_store_fails() {
    use hyperme_core::alerts::State;
    let store = store("alert_memory");
    block_on(store.add(due_task("Send the numbers", 16, 0))).unwrap();
    let mut s = setup(store.clone(), local(FRI, 9, 0), Feeds::default(), false);
    assert_eq!(block_on(s.runner.plan_alerts()).len(), 2);

    store.rig_fail_calls(true);
    s.runner.clock = FixedClock(local(FRI, 15, 50));
    let nudges = block_on(s.runner.plan_alerts());
    assert_eq!(nudges.len(), 2, "planned from memory");
    block_on(s.runner.run(&job(&nudges[0].id, JobKind::Nudge))).unwrap();
    {
        let shown = s.ui.nudges.lock().unwrap();
        assert_eq!(shown[0].title, "Send the numbers");
        assert_eq!(shown[0].detail, "Due at 16:00 · in 10 min");
    }
    s.runner
        .alerts
        .left(&nudges[0].id, State::Answered, local(FRI, 15, 51));
    assert!(block_on(s.runner.plan_alerts()).is_empty());

    // The store works again after the hour, and a write is the first to reach it (review of PR
    // 1326).
    store.rig_fail_calls(false);
    store.plan_alerts_by(Arc::new(FixedClock(local(FRI, 16, 1))));
    block_on(store.add(due_task("Call the garage", 9, 0))).unwrap();
    s.runner.clock = FixedClock(local(FRI, 16, 1));
    assert!(block_on(s.runner.plan_alerts()).is_empty());
    let mut again = setup(store, local(FRI, 16, 5), Feeds::default(), false);
    assert!(
        block_on(again.runner.plan_alerts()).is_empty(),
        "written down"
    );
}

/// The connectors share the scheduler's store instead of opening the same file again on every
/// call (refactor B3).
#[test]
fn the_connectors_share_the_schedulers_store() {
    use tauri::Manager;
    let app = tauri::test::mock_app();
    let store = store("shared");
    let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
    app.manage(Tasks {
        commands,
        store: store.clone(),
        alerts: Arc::new(Alerts::new(store.clone())),
        rules: DayRules::default(),
        on: true,
    });
    let shared = shared_store(app.handle()).expect("the managed store");
    assert!(Arc::ptr_eq(&shared, &store));
}

/// Spec 1293: with the switch of Meetings off, nothing of it opens beside the to-dos,
/// and neither a new day nor the end of the app finds anything to do.
#[test]
fn meetings_stay_closed_with_the_switch_off() {
    use tauri::Manager;
    let app = tauri::test::mock_app();
    let store = store("meetings_off");
    let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
    app.manage(Tasks {
        commands,
        store: store.clone(),
        alerts: Arc::new(Alerts::new(store)),
        rules: DayRules::default(),
        on: true,
    });
    crate::meetings::init(app.handle(), false);
    crate::meetings::tidy(app.handle());
    crate::meetings::quit(app.handle());
    assert!(crate::meetings::store(app.handle()).is_none());
}

/// AC-3: the scheduler runs with a config; a config that fails to load counts as off.
#[test]
fn the_scheduler_runs_with_a_config() {
    assert!(should_run_scheduler(Some(
        &hyperme_core::config::Config::default()
    )));
    assert!(!should_run_scheduler(None));
}

/// AC-7: with daily tasks off (no config at start-up), the store stays shared with the
/// connectors but every daily-task path (Home's Today, add and act, the connector review and its pull into tasks) refuses.
#[test]
fn daily_tasks_refuse_while_off() {
    use tauri::Manager;
    for on in [false, true] {
        let app = tauri::test::mock_app();
        let store = store(if on { "tasks_on" } else { "tasks_off" });
        let (commands, _rx) = tokio::sync::mpsc::unbounded_channel();
        app.manage(Tasks {
            commands,
            store: store.clone(),
            alerts: Arc::new(Alerts::new(store.clone())),
            rules: DayRules::default(),
            on,
        });
        assert!(shared_store(app.handle()).is_some());
        assert_eq!(daily_tasks_on(app.handle()), on);
        match tasks_on(app.handle()) {
            Ok(_) => assert!(on),
            Err(e) => {
                assert!(!on);
                assert_eq!(e, "daily tasks are off");
            }
        }
    }
}

/// #675 AC-3: after the upgrade a stored Gmail sync job reads mail and Review may check it,
/// beside Calendar's, with nothing to switch on.
#[test]
fn the_mail_and_calendar_jobs_read() {
    let connectors = hyperme_core::config::Config::parse(
        &format!(
            "{}\n[[connectors.accounts]]\nconnector = \"google\"\nlabel = \"work\"\n",
            hyperme_core::config::DEFAULT_CONFIG
        ),
        std::path::Path::new("c.toml"),
    )
    .unwrap()
    .connectors;
    let registry = hyperme_core::connector_settings::registry(None, &connectors).unwrap();
    for server in ["gmail", "calendar"] {
        let (_, found) = server::sync_target(&registry, &format!("google-{server}")).unwrap();
        assert_eq!(found.id, server);
        assert!(server::review_target(&registry, "google", server).is_ok());
    }
}

/// #675 AC-4a: the answers model is built in two places only, both started by the user: Chat
/// (`chats.rs`: a question with `day_context`, a mail summary) and a Draft (`mail_draft.rs`).
/// The Sync, Morning and RollOver jobs cannot build one: the runner and the MCP syncer hold no
/// model or provider (the patterns below list every field, so a new one fails to compile), and
/// no code they run, in the app or in core, names a model builder.
#[test]
fn ac4a_the_jobs_never_build_a_model_request() {
    let _ = |runner: DailyRunner<FixedClock, FakeSyncer, Arc<FakeUi>>| {
        let DailyRunner {
            store: _,
            alerts: _,
            clock: _,
            rules: _,
            syncer: _,
            syncs: _,
            ui: _,
        } = runner;
    };
    let _ = |syncer: server::McpSyncer| {
        let server::McpSyncer { app: _, store: _ } = syncer;
    };

    // Read at run time from the repository, so no other crate's source is compiled in.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |path: &str| {
        std::fs::read_to_string(root.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
    };
    // The code before the file's tests; `tasks/mod.rs` and the job files are read whole.
    let production = |path: &str| {
        let source = read(path);
        source.split("#[cfg(test)]").next().unwrap().to_owned()
    };
    for path in [
        "app/src-tauri/src/chats.rs",
        "app/src-tauri/src/mail_draft.rs",
    ] {
        assert!(production(path).contains("any::task_model("), "{path}");
    }
    let whole = [
        "app/src-tauri/src/tasks/mod.rs",
        "app/src-tauri/src/tasks/runner.rs",
        "app/src-tauri/src/tasks/today.rs",
        "app/src-tauri/src/tasks/nudges.rs",
    ];
    let before_tests = [
        "app/src-tauri/src/tasks/server.rs",
        "app/src-tauri/src/runtime.rs",
        "app/src-tauri/src/pill.rs",
        "app/src-tauri/src/home.rs",
        "app/src-tauri/src/calendar.rs",
        "crates/hyperme-core/src/sync.rs",
        "crates/hyperme-core/src/scheduler.rs",
        "crates/hyperme-core/src/brief.rs",
    ];
    let jobs = whole
        .iter()
        .map(|path| (path, read(path)))
        .chain(before_tests.iter().map(|path| (path, production(path))));
    for (path, code) in jobs {
        for builder in ["task_model(", "AnswerModel", "llm::"] {
            assert!(!code.contains(builder), "{path} names {builder}");
        }
    }
}

/// Answers Linear's pull as its server would with nothing assigned: empty pages, and the
/// account's user; records each tool called.
#[derive(Default)]
struct EmptyLinear(std::sync::Mutex<Vec<String>>);

impl hyperme_core::sync::ToolCaller for EmptyLinear {
    async fn call(
        &self,
        _server: &str,
        tool: &str,
        _args: serde_json::Value,
    ) -> Result<serde_json::Value, hyperme_core::sync::SyncError> {
        self.0.lock().unwrap().push(tool.to_owned());
        match tool {
            "list_issues" => {
                Ok(serde_json::json!({"issues": [], "cursor": null, "hasNextPage": false}))
            }
            "get_user" => Ok(serde_json::json!({"id": "user-me"})),
            other => Err(format!("{other} not expected").into()),
        }
    }
}

fn linear_config() -> hyperme_core::config::Config {
    hyperme_core::config::Config::parse(
        &format!(
            "{}\n[[connectors.accounts]]\nconnector = \"linear\"\nlabel = \"test\"\n",
            hyperme_core::config::DEFAULT_CONFIG
        ),
        std::path::Path::new("c.toml"),
    )
    .unwrap()
}

/// Spec 382 slice 6, AC-12, AC-14, R-21: Linear's server is a sync target, Review may check it
/// with the pull's three read tools, and a server pull reads every state type through them.
#[test]
fn a_linear_pull_runs() {
    use hyperme_core::health::PullEnd;
    let config = linear_config();
    let registry = hyperme_core::connector_settings::registry(None, &config.connectors).unwrap();
    let linear = registry.get("linear").expect("the Linear preset");
    let server_of = linear.server("linear").unwrap();
    assert!(server::sync_target(&registry, "linear-linear").is_some());
    assert!(server::review_target(&registry, "linear", "linear").is_ok());
    assert_eq!(
        server::review_allowlist(linear, server_of),
        ["list_issues", "get_issue", "get_user"]
    );
    let caller = EmptyLinear::default();
    let store = store("linear-runs");
    let pulled = block_on(pull_server(
        &caller,
        &store,
        linear,
        server_of,
        "linear:test",
        local(27, 9, 0),
    ));
    assert_eq!(*caller.0.lock().unwrap(), ["list_issues", "list_issues"]);
    assert_eq!(pulled.items, 0);
    assert_eq!(pulled.end, PullEnd::Done { held_back: 0 });
    assert!(pulled.failures.is_empty());
}

// --- The quick sheet (specs/391-dot-quick-sheet, slice 2) ---

/// Spec 391 AC-5, R-18, R-28: the sheet's Today is Home's Today block, built the same way from
/// one snapshot, cut to the next event that has not ended and the first `limit` lines in Home's
/// order; the count is every open, ready task, and "Waiting on" stays in Home.
#[test]
fn the_sheets_today_is_homes_today_with_a_limit() {
    let store = store("sheet_today");
    for title in [
        "Pay the invoice",
        "Call the bank",
        "Write the report",
        "Plan the week",
    ] {
        block_on(store.add(task(title, day(FRI), day(FRI)))).unwrap();
    }
    let blocker = block_on(store.add(task("Get the quote", day(FRI), day(FRI)))).unwrap();
    let mut blocked = task("Sign the contract", day(FRI), day(FRI));
    blocked.blocked_by = vec![blocker];
    block_on(store.add(blocked)).unwrap();
    let now = local(FRI, 9, 48);
    let clock = FixedClock(now);
    let rules = DayRules::default();
    let meetings = [
        meeting("Standup", local(FRI, 9, 0), 15),
        meeting("Review", local(FRI, 9, 40), 30),
        meeting("Planning", local(FRI, 10, 0), 60),
    ];
    let view = block_on(load_today(&store, &clock, &rules, now)).unwrap();
    let home = today_page(&view, &meetings, now, &clock, &RowLabels::default());

    let (snapshot, at) = block_on(load_snapshot(&store, &clock, &rules, now)).unwrap();
    let sheet = sheet_tasks(
        &snapshot,
        &at,
        &meetings,
        now,
        &clock,
        3,
        &RowLabels::default(),
    )
    .today;
    assert_eq!(sheet.count, 5, "every ready task, before the limit");
    assert_eq!(
        sheet.page.lines,
        home.lines[..3],
        "Home's rows, in Home's order"
    );
    assert_eq!(
        sheet
            .page
            .meetings
            .iter()
            .map(|m| (m.title.as_str(), m.now))
            .collect::<Vec<_>>(),
        [("Review", true)],
        "the next event that has not ended"
    );
    assert!(sheet.page.waiting.is_empty());
    assert_eq!(sheet.page.done_today, home.done_today);

    let evening = local(FRI, 18, 0);
    let late = sheet_tasks(
        &snapshot,
        &at,
        &meetings,
        evening,
        &FixedClock(evening),
        3,
        &RowLabels::default(),
    );
    assert!(late.today.page.meetings.is_empty(), "all ended");
    assert_eq!(limit_today(home, 10).page.lines.len(), 5);
}

/// Spec 391 AC-6, R-17: stale tasks wait for the owner, from the same snapshot as the sheet's
/// Today, with their creation time for the newest-first order.
#[test]
fn stale_tasks_wait_from_the_same_snapshot() {
    let store = store("sheet_stale");
    let mut stale = task("Renew the passport", day(THU), day(THU));
    stale.created_at = 1_234;
    let stale = block_on(store.add(stale)).unwrap();
    block_on(store.add(task("Fresh one", day(FRI), day(FRI)))).unwrap();
    for d in [FRI, FRI + 1, FRI + 2] {
        block_on(store.roll_over(day(d))).unwrap();
    }
    let now = local(FRI + 2, 10, 0);
    let clock = FixedClock(now);
    let (snapshot, at) =
        block_on(load_snapshot(&store, &clock, &DayRules::default(), now)).unwrap();
    let sheet = sheet_tasks(&snapshot, &at, &[], now, &clock, 10, &RowLabels::default());
    assert_eq!(
        sheet.stale,
        [hyperme_core::sheet::StaleWait {
            task: stale,
            title: "Renew the passport".to_owned(),
            at_ms: 1_234,
        }]
    );
    assert_eq!(sheet.today.count, 2, "a stale task is still in Today");
}

/// A connector registry and config whose one account reads a calendar from `url`, saved as
/// "Needs your OK": the Google preset under another id, its servers moved to `url`.
fn needs_ok_registry(
    store: &SqliteTaskStore,
    url: &str,
    name: &str,
) -> (
    hyperme_core::registry::Registry,
    hyperme_core::config::Connectors,
) {
    use hyperme_core::health::{ServerState, ServerStatus, ServerStatusStore};
    let dir = std::env::temp_dir().join(format!("hyperme-sheet-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let preset = include_str!("../../../../crates/hyperme-core/presets/google.toml")
        .replacen("id = \"google\"", "id = \"testcal\"", 1)
        .replace("https://calendarmcp.googleapis.com/mcp/v1self", url)
        .replace("https://gmailmcp.googleapis.com/mcp/v1", url);
    std::fs::write(dir.join("testcal.toml"), preset).unwrap();
    let connectors = hyperme_core::config::Connectors {
        accounts: vec![hyperme_core::connector_settings::AccountEntry {
            connector: "testcal".to_owned(),
            label: "personal".to_owned(),
            enabled: true,
            features: vec!["calendar".to_owned()],
            default_repo: None,
            repos: Vec::new(),
            default_destination: None,
            destinations: Vec::new(),
            granted_scopes: None,
            default_events: false,
        }],
        ..hyperme_core::config::Connectors::default()
    };
    let registry = hyperme_core::connector_settings::registry(Some(&dir), &connectors).unwrap();
    let needs_ok = ServerStatus {
        state: Some(ServerState::NeedsOk),
        ..ServerStatus::default()
    };
    store
        .save("testcal:personal", "calendar", &needs_ok)
        .unwrap();
    (registry, connectors)
}

/// Spec 391 AC-7, R-28: opening the sheet reads only the local stores. The connector waiting
/// on the owner has its server at a local test server, and the test fails if anything connects
/// to it while the sheet's data are read.
#[test]
fn the_sheet_reads_make_no_network_request() {
    use std::net::TcpListener;
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    server.set_nonblocking(true).unwrap();
    let url = format!("http://{}/mcp", server.local_addr().unwrap());
    let store = store("sheet_network");
    block_on(store.add(task("Pay the invoice", day(FRI), day(FRI)))).unwrap();
    let (registry, connectors) = needs_ok_registry(&store, &url, "network");

    let now = local(FRI, 9, 48);
    let clock = FixedClock(now);
    let (snapshot, at) =
        block_on(load_snapshot(&store, &clock, &DayRules::default(), now)).unwrap();
    let meetings = sync::meetings_on(&*store, at.today, &clock).unwrap();
    let tasks = sheet_tasks(
        &snapshot,
        &at,
        &meetings,
        now,
        &clock,
        20,
        &RowLabels::default(),
    );
    let waits = hyperme_core::sheet::needs_ok_waits(&registry, &connectors, &*store);
    let open = crate::sheet::open_view(Some(tasks), &waits, &[], true, None, Some(at.today));

    assert_eq!(open.waiting.len(), 1, "the connector waits");
    assert_eq!(open.tab, crate::sheet::SheetTab::Waiting);
    match server.accept() {
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
        other => panic!("the sheet's read connected to the server: {other:?}"),
    }
}

/// Spec 391 AC-7, R-28, R-32: with 10 000 tasks (200 of them in today), 1 000 dictations,
/// 200 threads and 50 dictionary suggestions on disk, opening the sheet (one snapshot, today's
/// meetings, connector states, suggestions, the opening tab) and each tab's own read through
/// the functions the commands use take under 20 ms at the median in a release build. Debug
/// builds (CI) run it too, with ten times the bound. Numbers: docs/results/.
#[test]
fn opening_the_sheet_and_each_tab_read_in_under_20_ms() {
    use hyperme_core::traits::History;
    use hyperme_platform::dictionary_store::DictionaryStore;
    use hyperme_platform::history::{ChatSettings, HistorySettings, SqliteHistory};
    let bound = if cfg!(debug_assertions) { 200.0 } else { 20.0 };

    let store = store("sheet_10k");
    for i in 0..10_000u32 {
        let planned = if i % 50 == 0 {
            day(FRI)
        } else {
            Date::from_calendar_date(2026, Month::December, 1 + (i % 28) as u8).unwrap()
        };
        block_on(store.add(task(&format!("Task {i}"), planned, day(THU)))).unwrap();
    }
    let (registry, connectors) = needs_ok_registry(&store, "https://127.0.0.1:9/mcp", "10k");
    let dir = std::env::temp_dir().join(format!("hyperme-app-sheet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let settings = HistorySettings {
        enabled: true,
        retention: hyperme_core::config::Retention::Unlimited,
        size_limit_bytes: 1 << 30,
    };
    let mut history = SqliteHistory::open(
        &dir.join("history"),
        settings,
        ChatSettings {
            keep: true,
            retention: hyperme_core::config::Retention::Unlimited,
        },
    )
    .unwrap();
    let tone: Vec<i16> = (0..240).map(|i| (i * 13 % 800) as i16).collect();
    for i in 0..1_000 {
        let id = history.begin(Some("TextEdit")).unwrap();
        history.append(id, &tone).unwrap();
        history
            .done(
                id,
                &format!("Dictation {i}: {}", "word ".repeat(40)),
                "heard",
                Some("en"),
            )
            .unwrap();
    }
    for t in 0..200 {
        let mut thread = None;
        for q in 0..5 {
            let answer = "An answer of a few sentences. ".repeat(10);
            let (id, _) = history
                .ask_answered(thread, &format!("Question {t}.{q}"), None, &answer)
                .unwrap();
            thread = Some(id);
        }
    }
    let mut dictionary = DictionaryStore::open(&dir.join("dictionary.sqlite3")).unwrap();
    for i in 0..50 {
        dictionary
            .note_suggestion(&format!("Word{i}"), &format!("word {i}"), None)
            .unwrap();
    }

    let now = local(FRI, 12, 0);
    // A full mail cache: 14 days of a busy inbox, for the rows' senders (#1029).
    {
        use hyperme_core::sync::{MailMeta, MailStore};
        let threads: Vec<MailMeta> = (0..1000)
            .map(|i| MailMeta {
                account: "google:personal".into(),
                id: format!("busy-{i}"),
                subject: format!("Invented subject {i}"),
                sender: hyperme_core::people::Mailbox::parse(&format!(
                    "Sender {i} <s{i}@example.test>"
                )),
                snippet: "Invented preview".repeat(8),
                received_at: now - SignedDuration::minutes(i),
                labels: vec!["INBOX".into()],
                to_answer: i % 3 == 0,
            })
            .collect();
        store.upsert(&threads).unwrap();
    }
    let clock = FixedClock(now);
    let rules = DayRules::default();
    let suggestions = || -> Vec<hyperme_core::sheet::SuggestionWait> {
        dictionary
            .suggestions()
            .unwrap()
            .into_iter()
            .map(|s| hyperme_core::sheet::SuggestionWait {
                written: s.written,
                heard: s.heard,
                at_ms: s.first_seen_ms,
            })
            .collect()
    };
    let open = || {
        let (snapshot, at) = block_on(load_snapshot(&store, &clock, &rules, now)).unwrap();
        let meetings = sync::meetings_on(&*store, at.today, &clock).unwrap();
        let tasks = sheet_tasks(
            &snapshot,
            &at,
            &meetings,
            now,
            &clock,
            20,
            // #1029: the rows' labels as an open builds them, the registry read again and the
            // whole mail cache read once (review of PR 1033).
            &RowLabels::new(
                &hyperme_core::registry::Registry::load(None, &[]).unwrap(),
                &*store,
            ),
        );
        let waits = hyperme_core::sheet::needs_ok_waits(&registry, &connectors, &*store);
        let view = crate::sheet::open_view(
            Some(tasks),
            &waits,
            &suggestions(),
            false,
            None,
            Some(at.today),
        );
        view.today.map_or(0, |t| t.count) + view.waiting.len()
    };
    let chat = || {
        let newest = history.threads(None, 1).unwrap();
        history.turns(newest[0].id).unwrap().len()
    };
    let dictations = || history.page(None, 10).unwrap().len();

    let reads: [(&str, &dyn Fn() -> usize); 3] = [
        ("open (Today, Waiting)", &open),
        ("Chat", &chat),
        ("Dictations", &dictations),
    ];
    for (name, read) in reads {
        let mut runs = Vec::new();
        for _ in 0..21 {
            let started = std::time::Instant::now();
            let rows = read();
            runs.push(started.elapsed().as_secs_f64() * 1000.0);
            assert!(rows > 0, "{name}");
        }
        runs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let (median, max) = (runs[runs.len() / 2], runs[runs.len() - 1]);
        println!("Sheet {name}, 21 runs: median {median:.2} ms, max {max:.2} ms");
        assert!(median < bound, "{name}: {median:.2} ms");
    }
}

// ---- Spec 381 slice 3: the mail part of the morning card ----

fn mail_feeds() -> Feeds {
    Feeds {
        events: vec!["sync:google-calendar".into()],
        mail: vec!["sync:google-gmail".into()],
        mail_mirrors: vec!["gmail".into()],
        mail_link: Some("https://mail.google.com/mail/#all/{id}".into()),
        mail_done: Some("SENT".into()),
        mail_off: false,
    }
}

/// A thread the account answered last, from its own address (the pull's done label).
fn sent_thread(account: &str, at: UtcDateTime) -> hyperme_core::sync::MailMeta {
    hyperme_core::sync::MailMeta {
        account: account.into(),
        id: format!("sent-{account}"),
        subject: "Invented answered thread".into(),
        sender: hyperme_core::people::Mailbox::parse("Me <me@example.test>"),
        snippet: "Invented".into(),
        received_at: at - SignedDuration::hours(4),
        labels: vec!["SENT".into()],
        to_answer: false,
    }
}

fn mail_sync_job() -> Job {
    let mut job = job("sync:google-gmail", JobKind::Sync("google-gmail".into()));
    job.allowlist = vec!["search_threads".into(), "get_thread".into()];
    job
}

/// Eight invented threads waiting, at mixed times, and a Reply task for two of them.
fn mail_store(name: &str, at: UtcDateTime) -> Arc<SqliteTaskStore> {
    use hyperme_core::sync::{MailMeta, MailStore};
    let store = store(name);
    let hours = [5, 1, 30, 2, 50, 7, 3, 9];
    let threads: Vec<MailMeta> = hours
        .iter()
        .enumerate()
        .map(|(i, h)| MailMeta {
            account: "google:personal".into(),
            id: format!("t{i}"),
            subject: format!("Invented subject {i}"),
            sender: hyperme_core::people::Mailbox::parse(&format!(
                "Sender {i} <s{i}@example.test>"
            )),
            snippet: format!("Invented preview {i}"),
            received_at: at - SignedDuration::hours(*h),
            labels: vec!["INBOX".into()],
            to_answer: true,
        })
        .collect();
    store.upsert(&threads).unwrap();
    for i in 1..=9 {
        block_on(store.add(task(&format!("To-do {i}"), day(FRI), day(THU)))).unwrap();
    }
    for thread in ["t1", "t3"] {
        // As a pull makes them: no day, arrived today.
        let mut reply = task(&format!("Reply: {thread}"), day(FRI), day(FRI));
        reply.day = None;
        block_on(store.upsert_mirror(
            NewTask {
                source: Source::Mirror {
                    name: "gmail".into(),
                    account: Some("google:personal".into()),
                    reference: thread.into(),
                    url: Some(format!("https://mail.google.com/mail/#all/{thread}")),
                    untrusted: true,
                },
                ..reply
            },
            None,
        ))
        .unwrap();
    }
    store
}

/// Spec 381 AC-4, AC-2, R-7, R-8: with a mail feed, the card's mail part says
/// "Updating…" until the mail pull returns, then holds every thread waiting newest first with
/// Reply's link, and Reply tasks are not among the to-dos.
#[test]
fn the_card_has_a_mail_part_newest_first() {
    let at = local(FRI, 7, 40);
    let store = mail_store("morning_mail_part", at);
    let mut s = setup(store, at, mail_feeds(), false);
    block_on(s.runner.run(&job("morning", JobKind::Morning))).unwrap();
    run_sync(&mut s, &mail_sync_job()).unwrap();
    let cards = s.ui.cards.lock().unwrap();
    assert_eq!(cards[0].0.mail, Some(Part::Pending));
    let Some(Part::Ready(items)) = &cards[1].0.mail else {
        panic!("the mail part should be ready after the pull");
    };
    let ids: Vec<&str> = items.iter().map(|m| m.thread.as_str()).collect();
    assert_eq!(ids, vec!["t1", "t3", "t6", "t0", "t5", "t7", "t2", "t4"]);
    assert_eq!(items[0].sender, "Sender 1");
    assert_eq!(
        items[0].link.as_deref(),
        Some("https://mail.google.com/mail/#all/t1")
    );
    let card = &cards[1].0;
    assert_eq!(card.top.len(), hyperme_core::brief::MORNING_TODOS);
    assert!(card.top.iter().all(|l| !l.title.starts_with("Reply:")));
    assert_eq!(card.more, 3);
}

/// Spec 381 AC-3, R-5 (#452): Reply's link on the card names the thread's own account, from the
/// address the account sends from, so the browser opens that account and not its default one.
#[test]
fn the_cards_reply_link_names_the_threads_account() {
    use hyperme_core::sync::MailStore;
    let at = local(FRI, 7, 40);
    let store = mail_store("morning_mail_account", at);
    store.upsert(&[sent_thread("google:personal", at)]).unwrap();
    let mut s = setup(store, at, mail_feeds(), false);
    block_on(s.runner.run(&job("morning", JobKind::Morning))).unwrap();
    run_sync(&mut s, &mail_sync_job()).unwrap();
    let cards = s.ui.cards.lock().unwrap();
    let Some(Part::Ready(items)) = &cards[1].0.mail else {
        panic!("the mail part should be ready after the pull");
    };
    assert_eq!(
        items[0].link.as_deref(),
        Some("https://mail.google.com/mail/?authuser=me%40example.test#all/t1")
    );
}

/// Issue #697, AC-1: a thread whose Reply to-do was dropped in HyperMe leaves the card's mail
/// part, its count and the "what's on today" answer (the day card), all through the one filter;
/// the thread whose to-do is still open stays (AC-3).
#[test]
fn a_reply_closed_in_hyperme_leaves_the_card_and_the_day_answer() {
    let at = local(FRI, 7, 40);
    let store = mail_store("morning_mail_closed", at);
    let t1 = store
        .open_now()
        .unwrap()
        .into_iter()
        .find(|t| t.title == "Reply: t1")
        .unwrap();
    let at_ms = (at - UtcDateTime::UNIX_EPOCH).whole_milliseconds() as i64;
    block_on(store.finish(t1.id, Finish::Dropped, at_ms)).unwrap();
    let mut synced = mail_sync_job();
    synced.last_status = Some(JobStatus::Ok);
    block_on(store.save_job(&synced)).unwrap();
    let s = setup(store, at, mail_feeds(), false);
    let card = block_on(s.runner.day_card()).unwrap();
    let Some(Part::Ready(items)) = &card.mail else {
        panic!("the mail part should be ready after the pull");
    };
    let ids: Vec<&str> = items.iter().map(|m| m.thread.as_str()).collect();
    assert_eq!(ids, vec!["t3", "t6", "t0", "t5", "t7", "t2", "t4"]);
    assert_eq!(card.mail_to_answer, Part::Ready(7));
}

/// The connectors' built-in registry and the store's mail senders, as Home reads them.
fn labels(store: &SqliteTaskStore) -> RowLabels {
    let registry = hyperme_core::registry::Registry::load(None, &[]).unwrap();
    RowLabels::new(&registry, store)
}

/// Spec 381 AC-5, R-9: Reply tasks in Today carry Reply, and Today keeps its order; other lines
/// do not. With no mail mirror (no mail account), no line does.
#[test]
fn reply_tasks_in_today_carry_reply() {
    let at = local(FRI, 7, 40);
    let store = mail_store("today_reply", at);
    let clock = FixedClock(at);
    let view = block_on(load_today(&store, &clock, &DayRules::default(), at)).unwrap();
    let before: Vec<TaskId> = today_page(&view, &[], at, &clock, &RowLabels::default())
        .lines
        .iter()
        .map(|l| l.id)
        .collect();

    let page = today_page(&view, &[], at, &clock, &labels(&store));
    let replies: Vec<&str> = page
        .lines
        .iter()
        .filter(|l| l.reply)
        .map(|l| l.title.as_str())
        .collect();
    assert_eq!(replies, vec!["t1", "t3"]);
    let after: Vec<TaskId> = page.lines.iter().map(|l| l.id).collect();
    assert_eq!(after, before, "Today keeps its order");

    let off = today_page(&view, &[], at, &clock, &RowLabels::default());
    assert!(off.lines.iter().all(|l| !l.reply));
}

/// #1029 AC-1, AC-3: a mail task reads its sender, then its subject without "Reply: ", in Home
/// and in the quick sheet; the stored title is untouched, and a renamed one keeps its name.
#[test]
fn a_mail_row_reads_sender_then_subject() {
    let at = local(FRI, 7, 40);
    let store = mail_store("mail_row_sender", at);
    let clock = FixedClock(at);
    let t3 = block_on(store.open())
        .unwrap()
        .into_iter()
        .find(|t| t.title == "Reply: t3")
        .unwrap();
    block_on(store.update(
        t3.id,
        TaskUpdate {
            title: Some("Ask about the slides".into()),
            ..TaskUpdate::default()
        },
    ))
    .unwrap();
    // A thread the mail cache no longer holds (kept 14 days): the subject alone.
    let mut gone = task("Reply: Old thread", day(FRI), day(FRI));
    gone.day = None;
    gone.source = Source::Mirror {
        name: "gmail".into(),
        account: Some("google:personal".into()),
        reference: "t-gone".into(),
        url: None,
        untrusted: true,
    };
    block_on(store.upsert_mirror(gone, None)).unwrap();
    // A sender with no name reads as its address (AC-1).
    {
        use hyperme_core::sync::{MailMeta, MailStore};
        store
            .upsert(&[MailMeta {
                account: "google:personal".into(),
                id: "t-bare".into(),
                subject: "Bare thread".into(),
                sender: hyperme_core::people::Mailbox::parse("bare@example.test"),
                snippet: String::new(),
                received_at: at - SignedDuration::hours(1),
                labels: vec!["INBOX".into()],
                to_answer: true,
            }])
            .unwrap();
    }
    let mut bare = task("Reply: Bare thread", day(FRI), day(FRI));
    bare.day = None;
    bare.source = Source::Mirror {
        name: "gmail".into(),
        account: Some("google:personal".into()),
        reference: "t-bare".into(),
        url: None,
        untrusted: true,
    };
    block_on(store.upsert_mirror(bare, None)).unwrap();
    let labels = labels(&store);

    let view = block_on(load_today(&store, &clock, &DayRules::default(), at)).unwrap();
    let page = today_page(&view, &[], at, &clock, &labels);
    let mail: Vec<(Option<&str>, &str, &str)> = page
        .lines
        .iter()
        .filter(|l| l.source.key == "mail")
        .map(|l| {
            (
                l.sender.as_deref(),
                l.title.as_str(),
                l.source.label.as_str(),
            )
        })
        .collect();
    assert!(
        mail.contains(&(Some("bare@example.test"), "Bare thread", "Mail")),
        "AC-1: the address stands in for a missing name: {mail:?}"
    );
    let mail: Vec<_> = mail.into_iter().filter(|m| m.1 != "Bare thread").collect();
    assert_eq!(
        mail,
        [
            (Some("Sender 1"), "t1", "Mail"),
            (Some("Sender 3"), "Ask about the slides", "Mail"),
            (None, "Old thread", "Mail"),
        ]
    );
    let stored = block_on(store.open()).unwrap();
    assert!(
        stored.iter().any(|t| t.title == "Reply: t1"),
        "AC-3: stored as before"
    );

    let (snapshot, now) =
        block_on(load_snapshot(&store, &clock, &DayRules::default(), at)).unwrap();
    let read = sheet_tasks(&snapshot, &now, &[], at, &clock, 20, &labels);
    let sheet = &read.today;
    let t1 = sheet.page.lines.iter().find(|l| l.title == "t1").unwrap();
    assert_eq!(
        t1.sender.as_deref(),
        Some("Sender 1"),
        "the quick sheet's row too"
    );
    // Spec 1049 5.6 (Not now): each Reply task names its mail thread, and only those do.
    let bare = sheet
        .page
        .lines
        .iter()
        .find(|l| l.title == "Bare thread")
        .unwrap();
    assert!(
        read.threads
            .contains(&(bare.id, "google:personal".to_owned(), "t-bare".to_owned()))
    );
    let replies: Vec<_> = sheet
        .page
        .lines
        .iter()
        .filter(|l| l.reply)
        .map(|l| l.id)
        .collect();
    assert!(read.threads.iter().all(|(id, _, _)| replies.contains(id)));
}

/// #1029 AC-4: each row carries its source: You for a task added in HyperMe, Mail, the
/// connector's name for GitHub and Linear mirrors, in Today and in Later; a mirror whose pull
/// is gone shows its source's name.
#[test]
fn every_row_carries_its_source() {
    let at = local(FRI, 7, 40);
    let store = mail_store("row_sources", at);
    let clock = FixedClock(at);
    let mirror = |title: &str, name: &str, planned: Date| NewTask {
        source: Source::Mirror {
            name: name.into(),
            account: None,
            reference: title.to_owned(),
            url: None,
            untrusted: true,
        },
        ..task(title, planned, day(FRI))
    };
    for (title, name) in [
        ("Fix the login page", "issues"),
        ("Plan the sprint", "linear"),
        ("From a removed server", "custom"),
    ] {
        block_on(store.upsert_mirror(mirror(title, name, day(FRI)), None)).unwrap();
    }
    block_on(store.upsert_mirror(mirror("Ship the release", "linear", day(28)), None)).unwrap();
    let labels = labels(&store);

    let view = block_on(load_today(&store, &clock, &DayRules::default(), at)).unwrap();
    let page = today_page(&view, &[], at, &clock, &labels);
    let tag = |title: &str| {
        let row = page.lines.iter().find(|l| l.title == title).unwrap();
        (row.source.key.clone(), row.source.label.clone())
    };
    let pair = |k: &str, l: &str| (k.to_owned(), l.to_owned());
    assert_eq!(tag("To-do 1"), pair("you", "You"));
    assert_eq!(tag("t1"), pair("mail", "Mail"));
    assert_eq!(tag("Fix the login page"), pair("github", "GitHub"));
    assert_eq!(tag("Plan the sprint"), pair("linear", "Linear"));
    assert_eq!(tag("From a removed server"), pair("other", "custom"));
    assert!(
        page.lines
            .iter()
            .filter(|l| l.source.key != "mail")
            .all(|l| l.sender.is_none())
    );

    let later = block_on(load_later(
        &store,
        &clock,
        &DayRules::default(),
        at,
        &labels,
    ))
    .unwrap();
    let ship = later
        .iter()
        .flat_map(|d| &d.lines)
        .find(|l| l.title == "Ship the release")
        .unwrap();
    assert_eq!(ship.source.label, "Linear", "Later's rows too");
}

/// #1167 AC-1, AC-2: a row mirrored from an issue pull (GitHub's, Linear's) carries the issue's
/// page, in Today and in Later, and the command that opens it reads the same link; a mail task,
/// the user's own, a mirror whose pull is gone, and a link that is not https carry none.
#[test]
fn an_issue_row_carries_its_page() {
    let at = local(FRI, 7, 40);
    let store = mail_store("issue_links", at);
    let clock = FixedClock(at);
    let mirror = |title: &str, name: &str, url: &str, planned: Date| NewTask {
        source: Source::Mirror {
            name: name.into(),
            account: None,
            reference: title.to_owned(),
            url: Some(url.to_owned()),
            untrusted: true,
        },
        ..task(title, planned, day(FRI))
    };
    let github = "https://github.com/o/r/issues/7";
    let linear = "https://linear.app/acme/issue/MOB-42/plan-the-sprint";
    for (title, name, url) in [
        ("Fix the login page", "issues", github),
        ("Plan the sprint", "linear", linear),
        ("From a removed server", "custom", "https://example.com/1"),
        ("Plain http", "issues", "http://github.com/o/r/issues/8"),
    ] {
        block_on(store.upsert_mirror(mirror(title, name, url, day(FRI)), None)).unwrap();
    }
    let ship = "https://linear.app/acme/issue/MOB-43/ship";
    block_on(store.upsert_mirror(mirror("Ship the release", "linear", ship, day(28)), None))
        .unwrap();
    let labels = labels(&store);

    let view = block_on(load_today(&store, &clock, &DayRules::default(), at)).unwrap();
    let page = today_page(&view, &[], at, &clock, &labels);
    let link = |title: &str| {
        let row = page.lines.iter().find(|l| l.title == title).unwrap();
        row.link.clone()
    };
    assert_eq!(link("Fix the login page").as_deref(), Some(github));
    assert_eq!(link("Plan the sprint").as_deref(), Some(linear));
    for title in ["To-do 1", "t1", "From a removed server", "Plain http"] {
        assert_eq!(link(title), None, "{title}");
    }

    let later = block_on(load_later(
        &store,
        &clock,
        &DayRules::default(),
        at,
        &labels,
    ))
    .unwrap();
    let row = later
        .iter()
        .flat_map(|d| &d.lines)
        .find(|l| l.title == "Ship the release")
        .unwrap();
    assert_eq!(row.link.as_deref(), Some(ship), "Later's rows too");

    // AC-2: the command reads the stored task's link the same way, by id.
    for line in &page.lines {
        let task = block_on(store.task(line.id)).unwrap().unwrap();
        assert_eq!(labels.issue_link(&task.source), line.link, "{}", line.title);
    }
}

/// Spec 381 AC-3, R-5: a Reply task's link is its thread in Gmail from the mail pull's link, in
/// the thread's own account once its address is known; a task that mirrors something else has
/// none.
#[test]
fn a_reply_tasks_link_is_its_thread() {
    use hyperme_core::sync::MailStore;
    let at = local(FRI, 7, 40);
    let store = store("reply_link_account");
    let pulls = vec![(
        "gmail".to_owned(),
        Some("https://mail.google.com/mail/#all/{id}".to_owned()),
        Some("SENT".to_owned()),
    )];
    let mirror = |name: &str| hyperme_core::brief::MirrorRef {
        name: name.into(),
        account: Some("google:personal".into()),
        reference: "18c2f0".into(),
        url: None,
    };
    // The account's address not known yet: the browser's default account.
    assert_eq!(
        reply_link(&mirror("gmail"), &pulls, &*store).as_deref(),
        Some("https://mail.google.com/mail/#all/18c2f0")
    );
    assert_eq!(reply_link(&mirror("github"), &pulls, &*store), None);
    // AC-3 (#452): once the account has sent from its address, the link names it.
    store.upsert(&[sent_thread("google:personal", at)]).unwrap();
    assert_eq!(
        reply_link(&mirror("gmail"), &pulls, &*store).as_deref(),
        Some("https://mail.google.com/mail/?authuser=me%40example.test#all/18c2f0")
    );
}

// --- Later (#531) ----------------------------------------------------------------------------

fn dec(d: u8) -> Date {
    Date::from_calendar_date(2026, Month::December, d).unwrap()
}

/// #531 AC-3: Later's days from Friday 27 November: "Tomorrow", then weekday names for the rest
/// of the coming week, then short dates; each day's rows are Home's task rows, a due time marked.
#[test]
fn later_days_are_labelled_tomorrow_weekdays_then_dates() {
    let store = store("later_labels");
    for (title, planned) in [
        ("A week on", dec(4)),
        ("Six days on", dec(3)),
        ("Sunday's", day(29)),
        ("Saturday's", day(28)),
        ("Today's", day(FRI)),
    ] {
        block_on(store.add(task(title, planned, day(FRI)))).unwrap();
    }
    let mut timed = task("Dentist", day(28), day(FRI));
    timed.due = Some(hyperme_core::tasks::Due {
        date: day(28),
        time: Some(Time::from_hms(10, 0, 0).unwrap()),
    });
    block_on(store.add(timed)).unwrap();

    let now = local(FRI, 9, 30);
    let later = block_on(load_later(
        &store,
        &FixedClock(now),
        &DayRules::default(),
        now,
        &RowLabels::default(),
    ))
    .unwrap();
    let days: Vec<(&str, &str)> = later
        .iter()
        .map(|d| (d.label.as_str(), d.day.as_str()))
        .collect();
    assert_eq!(
        days,
        [
            ("Tomorrow", "2026-11-28"),
            ("Sunday", "2026-11-29"),
            ("Thursday", "2026-12-03"),
            ("Fri 4 Dec", "2026-12-04"),
        ]
    );
    let tomorrow: Vec<(&str, &[String])> = later[0]
        .lines
        .iter()
        .map(|l| (l.title.as_str(), l.marks.as_slice()))
        .collect();
    assert_eq!(
        tomorrow,
        [
            ("Dentist", &["by 10:00".to_owned()][..]),
            ("Saturday's", &[][..])
        ]
    );
}

/// #531 AC-3, review of PR 531: a deadline after the listed day is shown, a deadline without a
/// time reads "deadline", and a date in another year carries the year.
#[test]
fn later_marks_deadlines_and_years() {
    let store = store("later_deadlines");
    let due = |date: Date| Some(hyperme_core::tasks::Due { date, time: None });
    let mut plan = task("Draft the report", day(28), day(FRI));
    plan.due = due(dec(4));
    block_on(store.add(plan)).unwrap();
    let mut file = task("File the taxes", day(30), day(FRI));
    file.due = due(day(30));
    block_on(store.add(file)).unwrap();
    let next_year = Date::from_calendar_date(2027, Month::January, 8).unwrap();
    block_on(store.add(task("Renew the domain", next_year, day(FRI)))).unwrap();

    let now = local(FRI, 9, 30);
    let later = block_on(load_later(
        &store,
        &FixedClock(now),
        &DayRules::default(),
        now,
        &RowLabels::default(),
    ))
    .unwrap();
    assert_eq!(later[0].lines[0].marks, ["by Fri 4 Dec"]);
    assert_eq!(later[1].lines[0].marks, ["deadline"]);
    assert_eq!(later[2].label, "Fri 8 Jan 2027");
}

/// #531 AC-2, the owner's case: at 00:25 on Saturday 28 the logical day is still Friday (Day
/// start 04:00), so a task for Saturday is Later's "Tomorrow", not Today's. At 04:00 it moves to
/// Today and leaves Later.
#[test]
fn later_counts_today_from_day_start() {
    let store = store("later_day_start");
    block_on(store.add(task("Call the bank", day(28), day(FRI)))).unwrap();
    let rules = DayRules::default();

    let night = local(28, 0, 25);
    let later = block_on(load_later(
        &store,
        &FixedClock(night),
        &rules,
        night,
        &RowLabels::default(),
    ))
    .unwrap();
    assert_eq!(later.len(), 1);
    assert_eq!(later[0].label, "Tomorrow");
    assert_eq!(later[0].lines[0].title, "Call the bank");
    let view = block_on(load_today(&store, &FixedClock(night), &rules, night)).unwrap();
    assert!(view.lines.is_empty());

    let morning = local(28, 4, 0);
    let later = block_on(load_later(
        &store,
        &FixedClock(morning),
        &rules,
        morning,
        &RowLabels::default(),
    ))
    .unwrap();
    assert!(later.is_empty());
    let view = block_on(load_today(&store, &FixedClock(morning), &rules, morning)).unwrap();
    assert_eq!(view.lines[0].title, "Call the bank");
}

/// #531 AC-4: a later task waiting on an open blocker shows, marked "after" the blocker.
#[test]
fn a_waiting_later_task_is_marked_after_its_blocker() {
    let store = store("later_waiting");
    let ins = block_on(store.add(task("Call the insurance", day(FRI), day(FRI)))).unwrap();
    let mut send = task("Send Ana the numbers", day(28), day(FRI));
    send.blocked_by = vec![ins];
    block_on(store.add(send)).unwrap();

    let now = local(FRI, 9, 30);
    let later = block_on(load_later(
        &store,
        &FixedClock(now),
        &DayRules::default(),
        now,
        &RowLabels::default(),
    ))
    .unwrap();
    assert_eq!(later[0].lines[0].marks, ["after Call the insurance"]);
}

/// Spec 1291, AC-16 to AC-18 (R-23, R-33, R-34): put off to 15:30, a to-do leaves Today for Later
/// and is back, first, at 15:30; Tomorrow on it is a day the user gives, so it is no longer put off.
#[test]
fn a_put_off_todo_leaves_today_until_its_time() {
    let store = store("put_off");
    let rules = DayRules::default();
    let id = block_on(store.add(task("Call the insurance", day(FRI), day(FRI)))).unwrap();
    block_on(store.add(task("Pay the bill", day(FRI), day(FRI)))).unwrap();
    let morning = FixedClock(local(FRI, 9, 30));
    let half_past =
        hyperme_core::tasks::Reminder::on(day(FRI), Time::from_hms(15, 30, 0).ok(), &morning);
    let row = block_on(store.task(id)).unwrap().unwrap();
    let change = row.put_off(half_past, morning.0, &morning, &rules).unwrap();
    block_on(store.update(id, change)).unwrap();

    let lists = |now: UtcDateTime| {
        let (clock, labels) = (FixedClock(now), RowLabels::default());
        let today = block_on(load_today(&store, &clock, &rules, now)).unwrap();
        let later = block_on(load_later(&store, &clock, &rules, now, &labels)).unwrap();
        (
            today.lines.into_iter().map(|l| l.title).collect::<Vec<_>>(),
            later.into_iter().map(|d| d.day).collect::<Vec<_>>(),
        )
    };
    let today = |titles: &[&str]| titles.iter().map(|t| (*t).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        lists(local(FRI, 15, 29)),
        (today(&["Pay the bill"]), today(&["2026-11-27"]))
    );
    assert_eq!(
        lists(local(FRI, 15, 30)),
        (today(&["Call the insurance", "Pay the bill"]), vec![])
    );

    block_on(act(&store, id, Act::Tomorrow, day(FRI), ms(morning.0))).unwrap();
    assert_eq!(block_on(store.task(id)).unwrap().unwrap().remind, None);
    assert_eq!(lists(local(FRI, 15, 30)).1, ["2026-11-28"]);
}

/// #531 AC-6: a Later row's actions are Today's: done counts in today's log and leaves Later,
/// rename renames, drop drops.
#[test]
fn later_rows_act_like_todays() {
    let store = store("later_act");
    let done = block_on(store.add(task("Renew the passport", day(30), day(FRI)))).unwrap();
    let renamed = block_on(store.add(task("Book a room", day(30), day(FRI)))).unwrap();
    let dropped = block_on(store.add(task("Old idea", dec(10), day(FRI)))).unwrap();
    let now = local(FRI, 9, 30);
    let clock = FixedClock(now);
    let rules = DayRules::default();

    block_on(act(&store, done, Act::Done, day(FRI), ms(now))).unwrap();
    block_on(act(
        &store,
        renamed,
        Act::Rename("Book the offsite room".into()),
        day(FRI),
        ms(now),
    ))
    .unwrap();
    block_on(act(&store, dropped, Act::Drop, day(FRI), ms(now))).unwrap();

    let later = block_on(load_later(
        &store,
        &clock,
        &rules,
        now,
        &RowLabels::default(),
    ))
    .unwrap();
    let titles: Vec<&str> = later
        .iter()
        .flat_map(|d| d.lines.iter().map(|l| l.title.as_str()))
        .collect();
    assert_eq!(titles, ["Book the offsite room"]);
    let view = block_on(load_today(&store, &clock, &rules, now)).unwrap();
    assert_eq!(view.done_today, 1);
    assert_eq!(store.day_log(day(FRI)).unwrap().done, 1);
}

/// Spec 92, R-21, amended (owner, 5 December 2026, picked "Since you last looked"); spec 391,
/// R-12: with no morning card today, a task added by voice is new, so Home's dot and the mark on
/// Hyper turn on; its undo takes the "new" away, so the dot goes off again.
#[test]
fn a_task_added_with_no_morning_card_is_new_until_undone() {
    use hyperme_core::commands::task_actions::{self, AddTask, Change, Plan};
    let store = store("no_card_new");
    let now = local(FRI, 15, 30);
    let clock = FixedClock(now);
    let rules = DayRules::default();
    let has_new = || {
        let view = block_on(load_today(&store, &clock, &rules, now)).unwrap();
        today_page(&view, &[], now, &clock, &RowLabels::default()).has_new
    };
    assert!(!has_new());
    let plan = Plan {
        change: Change::Add(vec![AddTask {
            title: "Check the mark".into(),
            notes: None,
            day: Some(day(FRI)),
            due: None,
            after: None,
        }]),
        questions: Vec::new(),
    };
    let added_at = ms(local(FRI, 15, 0));
    let applied = block_on(task_actions::apply(
        plan,
        &*store,
        added_at,
        day(FRI),
        &clock,
        &rules,
    ))
    .unwrap();
    assert_eq!(
        store.morning_at(day(FRI)).unwrap(),
        None,
        "no morning card today"
    );
    assert!(has_new(), "added today with no card: new");
    let mut reads = Reads::default();
    let began = reads.begin();
    assert_eq!(reads.end(Ok(has_new()), began), Some(true));

    block_on(task_actions::undo(applied.undo, &*store)).unwrap();
    assert!(!has_new(), "undone: nothing new");
    let began = reads.begin();
    assert_eq!(
        reads.end(Ok(has_new()), began),
        Some(false),
        "the dot goes off"
    );
}

/// Review of PR 538: a read of Today sets Home's dot as it found it; a failed read leaves the
/// dot as it was, and a read that a look at Today overtook never lights it again.
#[test]
fn a_look_during_a_read_of_today_keeps_the_dot_off() {
    let mut reads = Reads::default();
    let began = reads.begin();
    assert_eq!(reads.end(Ok(true), began), Some(true));
    let began = reads.begin();
    assert_eq!(reads.end(Ok(false), began), Some(false));
    let began = reads.begin();
    assert_eq!(reads.end(Err("store busy".into()), began), None);
    let began = reads.begin();
    reads.look();
    assert_eq!(reads.end(Ok(true), began), None, "looked at meanwhile");
}

/// #1134: reads of Today that overlap may end in any order. An older read that saw nothing new
/// never turns the dot off after a newer one found something new; the newest read decides.
#[test]
fn an_older_read_of_today_never_undoes_a_newer_one() {
    let mut reads = Reads::default();
    let first = reads.begin();
    let second = reads.begin();
    let third = reads.begin();
    assert_eq!(
        reads.end(Ok(true), third),
        Some(true),
        "the newest read sets the dot"
    );
    assert_eq!(
        reads.end(Ok(false), first),
        None,
        "an older read ends later"
    );
    assert_eq!(reads.end(Ok(false), second), None, "and another");

    // Once the newest read has ended, a read that begins later decides again.
    let fourth = reads.begin();
    assert_eq!(reads.end(Ok(false), fourth), Some(false));
}

// ---- Issue #745: a tool switched Off stops the background sync that uses it ----

/// `google:personal` with the Google tools in `off` switched Off, as Settings saves them.
fn google_off(
    off: &[&str],
) -> (
    hyperme_core::registry::Registry,
    hyperme_core::config::Connectors,
) {
    let (_, mut connectors) = google_with(&["personal"]);
    for tool in off {
        hyperme_core::connector_settings::set_tool(
            &mut connectors,
            "google",
            tool,
            hyperme_core::registry::ToolAccess::Off,
        )
        .unwrap();
    }
    let registry = hyperme_core::connector_settings::registry(None, &connectors).unwrap();
    (registry, connectors)
}

/// Records every tool called and answers like [`FakeMail`]; refuses nothing, so only the pull
/// decides what is called.
#[derive(Default)]
struct CountingMail(std::sync::Mutex<Vec<String>>);

impl hyperme_core::sync::ToolCaller for CountingMail {
    async fn call(
        &self,
        server: &str,
        tool: &str,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, hyperme_core::sync::SyncError> {
        self.0.lock().unwrap().push(tool.to_owned());
        FakeMail(None).call(server, tool, args).await
    }
}

/// Issue #745, AC-1 (app part): the pull of a sync job, which runs under any stored job row,
/// never calls a tool switched Off: with `search_threads` Off it calls nothing on Gmail; with
/// only `get_thread` Off it lists the inbox and reads no thread. Review's tools follow.
#[test]
fn issue745_ac1_a_server_pull_never_calls_an_off_tool() {
    let store = store("745-pull");
    let now = local(27, 9, 0);
    for (off, called, review) in [
        (&["search_threads"][..], &[][..], &[][..]),
        (
            &["get_thread"][..],
            &["search_threads"][..],
            &["search_threads"][..],
        ),
        (
            &[][..],
            &["search_threads"][..],
            &["search_threads", "get_thread"][..],
        ),
    ] {
        let (registry, _) = google_off(off);
        let google = registry.get("google").unwrap();
        let gmail = google.server("gmail").unwrap();
        let caller = CountingMail::default();
        block_on(pull_server(
            &caller,
            &store,
            google,
            gmail,
            "google:personal",
            now,
        ));
        let calls = caller.0.lock().unwrap().clone();
        let mut tools = calls.clone();
        tools.dedup();
        assert_eq!(tools, called, "off {off:?}: {calls:?}");
        assert_eq!(review_allowlist(google, gmail), review, "off {off:?}");
        // Review and the sign-in check (review of PR 805): nothing to run is "not checked",
        // never "works, 0 threads".
        assert_eq!(
            server::not_checked(google, gmail).as_deref(),
            match off {
                ["search_threads"] => Some("Mail · not checked: search_threads is Off"),
                _ => None,
            },
            "off {off:?}"
        );
    }
}

/// Issue #745, AC-3: with `search_threads` switched Off the feeds have no mail job and say mail
/// is off; the morning card and the "what's on today" answer then say mail is not updating, in
/// place of the count and the list, and nothing else of the card changes. Calendar still feeds.
#[test]
fn issue745_ac3_the_card_and_day_answer_say_mail_is_not_updating() {
    let (registry, connectors) = google_off(&["search_threads"]);
    let feeds = server::feeds_of(&registry, &connectors);
    assert!(feeds.mail.is_empty(), "{feeds:?}");
    assert!(feeds.mail_off);
    assert_eq!(feeds.events, ["sync:google-calendar"]);

    let at = local(FRI, 8, 30);
    let s = setup(mail_store("745-card", at), at, feeds, false);
    let card = block_on(s.runner.day_card()).unwrap();
    assert!(card.mail_off);
    assert_eq!(card.mail, None, "no mail list that no longer changes");
    let morning = crate::pill::morning_view(&card);
    assert_eq!(morning.mail.as_deref(), Some(crate::pill::MAIL_OFF));
    assert!(morning.mail_part.is_none());
    let text = crate::pill::day_view(&card).text();
    assert!(text.contains(crate::pill::MAIL_OFF), "{text}");
    assert!(!text.contains("to answer"), "{text}");

    // Back on: the mail feed returns and the line goes.
    let (registry, connectors) = google_off(&[]);
    let feeds = server::feeds_of(&registry, &connectors);
    assert!(!feeds.mail_off);
    assert_eq!(feeds.mail, ["sync:google-gmail"]);
    // Only the thread read Off: mail still updates, so the card says nothing.
    let (registry, connectors) = google_off(&["get_thread"]);
    assert!(!server::feeds_of(&registry, &connectors).mail_off);
}

/// Issue #902, AC-2 and AC-4: with five ready to-dos in Today of every kind (typed with no day,
/// one older with no day, planned today, planned yesterday and not yet rolled over, a mail
/// to-do as a pull makes it) and one with a blocker, the day answer counts all six, dated the
/// local day, and Chat's `day_context` for today lists those six;
/// one planned tomorrow stays tomorrow's, and a task done today but planned before, or a
/// blocker planned far ahead, is sent for no day.
#[test]
fn issue902_the_day_answer_and_chat_see_every_todo_of_today() {
    let at = local(FRI, 9, 15);
    let store = store("902-today");
    let undated = |title: &str, arrived: Date| NewTask {
        day: None,
        ..task(title, arrived, arrived)
    };
    for new in [
        undated("Typed to-do", day(FRI)),
        undated("Older undated to-do", day(THU)),
        task("Planned today", day(FRI), day(THU)),
        task("Planned yesterday", day(THU), day(THU)),
        task("Planned tomorrow", day(28), day(FRI)),
    ] {
        block_on(store.add(new)).unwrap();
    }
    // Not in Today, though the snapshot carries them: one done today but planned yesterday,
    // and an open blocker of a Today task planned far ahead (first review of PR 913).
    let done = block_on(store.add(task("Done earlier task", day(THU), day(THU)))).unwrap();
    block_on(store.finish(done, Finish::Done, ms(at))).unwrap();
    let far = Date::from_calendar_date(2026, Month::December, 20).unwrap();
    let blocker = block_on(store.add(task("Far blocker", far, day(FRI)))).unwrap();
    block_on(store.add(NewTask {
        blocked_by: vec![blocker],
        ..task("Waiting on the far one", day(FRI), day(FRI))
    }))
    .unwrap();
    block_on(store.upsert_mirror(
        NewTask {
            source: Source::Mirror {
                name: "gmail".into(),
                account: Some("google:personal".into()),
                reference: "t1".into(),
                url: Some("https://mail.google.com/mail/#all/t1".into()),
                untrusted: true,
            },
            ..undated("Reply: invented subject", day(FRI))
        },
        None,
    ))
    .unwrap();
    let today_titles = [
        "Typed to-do",
        "Older undated to-do",
        "Planned today",
        "Planned yesterday",
        "Reply: invented subject",
        "Waiting on the far one",
    ];

    let s = setup(store.clone(), at, Feeds::default(), false);
    let card = block_on(s.runner.day_card()).unwrap();
    assert_eq!(card.date, day(FRI));
    // Home's own rule for the one with a blocker far ahead; the count is all six either way.
    assert_eq!(
        card.top.len() + card.more + card.waiting_on,
        6,
        "{:?}",
        card.top
    );
    let text = crate::pill::day_view(&card).text();
    assert!(text.starts_with("Today · Friday 27"), "{text}");

    let sent = |range: &str| -> serde_json::Value {
        let json = block_on(day_context_in(
            &store,
            &FixedClock(at),
            &DayRules::default(),
            at,
            range,
        ))
        .unwrap();
        serde_json::from_str(&json).unwrap()
    };
    let today = sent("today");
    assert_eq!(today["days"][0]["date"], "2026-11-27");
    let listed: Vec<String> = today["days"][0]["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["title"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(listed.len(), 6, "{listed:?}");
    for title in today_titles {
        assert!(
            listed.iter().any(|l| l.contains(title)),
            "{title}: {listed:?}"
        );
    }
    let week = sent("this_week").to_string();
    for title in ["Done earlier task", "Far blocker"] {
        assert!(!week.contains(title), "{title}: {week}");
    }
    let tomorrow = sent("tomorrow");
    let listed = tomorrow["days"][0]["tasks"].to_string();
    assert!(listed.contains("Planned tomorrow"), "{listed}");
    assert!(!listed.contains("Typed to-do"), "{listed}");
}

/// Spec 1049 AC-7 (the header's date, frames A and C): today ends at the next day's start, in
/// the offset the zone has a day on. At 14:00 UTC on Saturday 24 October 2026 the Mac is on UTC+2
/// until 01:00 UTC on Sunday, then UTC+1: Sunday's 04:00 is 03:00 UTC, not 02:00.
#[test]
fn today_ends_at_the_next_day_start_in_the_offset_then() {
    struct Autumn;
    impl hyperme_core::schedule::Zone for Autumn {
        fn offset_at(&self, at: UtcDateTime) -> UtcOffset {
            let change = time::macros::utc_datetime!(2026-10-25 01:00);
            UtcOffset::from_hms(if at < change { 2 } else { 1 }, 0, 0).unwrap()
        }
    }
    let at = time::macros::utc_datetime!(2026-10-24 14:00);
    let end = time::macros::utc_datetime!(2026-10-25 03:00);
    assert_eq!(
        next_day_start(&Autumn, &DayRules::default(), at),
        Ok(ms(end))
    );
    // Before the day start, today is still yesterday: at 01:00 local it ends at 04:00 the same date.
    let early = time::macros::utc_datetime!(2026-11-17 00:00);
    let ends = time::macros::utc_datetime!(2026-11-17 03:00);
    assert_eq!(
        next_day_start(&FixedClock(early), &DayRules::default(), early),
        Ok(ms(ends))
    );
}
