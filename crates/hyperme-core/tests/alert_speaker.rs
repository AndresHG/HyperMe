//! Spec 1291, slice 2c: when the alert shows, when it goes, and what is let go or marked. The rules
//! run here against a pretend screen that does what the app does with each answer. The costly
//! failure is a reminder that never speaks. Tests cite `specs/1291-alerts/spec.md`.

use std::time::{Duration, Instant};

use hyperme_core::alerts::{
    self, Calls, Conditions, Input, Now, Place, Row, Rules, Speaker, State, about, joins,
    reconcile, waiting_todos, words,
};
use hyperme_core::call_sense::{Cause, ProcessUse, Senses};
use hyperme_core::schedule::Zone;
use hyperme_core::sync::Meeting;
use hyperme_core::tasks::{DayRules, Due, Reminder, Source, Status, Task, TaskId};
use time::{Date, Month, SignedDuration, Time, UtcDateTime, UtcOffset};

struct Utc;

/// [`alerts::close`] with Settings as they come (R-62).
fn close(rows: &[Row], key: &str, state: State, now: UtcDateTime) -> Vec<Row> {
    alerts::close(rows, key, state, now, Rules::default().lead())
}

impl Zone for Utc {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::UTC
    }
}

fn day() -> Date {
    Date::from_calendar_date(2026, Month::November, 27).unwrap()
}

fn at(h: u8, m: u8) -> UtcDateTime {
    UtcDateTime::new(day(), Time::from_hms(h, m, 0).unwrap())
}

fn todo(id: TaskId, title: &str, due: Option<(u8, u8)>) -> Task {
    Task {
        id,
        title: title.into(),
        notes: None,
        status: Status::Open,
        day: None,
        due: due.map(|(h, m)| Due {
            date: day(),
            time: Some(Time::from_hms(h, m, 0).unwrap()),
        }),
        remind: None,
        source: Source::HyperMe,
        created_at: 0,
        arrived_day: day(),
        rolled: 0,
        finished_at: None,
        blocked_by: Vec::new(),
        check_date: false,
    }
}

/// A to-do put off until `h:m`.
fn put_off(id: TaskId, title: &str, h: u8, m: u8) -> Task {
    let mut task = todo(id, title, None);
    let hour = Time::from_hms(h, m, 0).unwrap();
    let reminder = Reminder::on(day(), hour, &Utc);
    let change = task.put_off(reminder, at(8, 0), &Utc, &DayRules::default());
    task.remind = change.expect("still ahead").remind.unwrap();
    task
}

fn meeting(id: &str, title: &str, start: UtcDateTime) -> Meeting {
    Meeting {
        id: id.into(),
        title: title.into(),
        start,
        end: start + SignedDuration::minutes(30),
        account: "google:work".into(),
        url: Some("https://meet.example/x".into()),
        popups: Vec::new(),
    }
}

/// The app and its screen, as far as the alert goes.
struct Mac {
    speaker: Speaker,
    rows: Vec<Row>,
    tasks: Vec<Task>,
    meetings: Vec<Meeting>,
    conditions: Conditions,
    now: UtcDateTime,
    instant: Instant,
    input: Input,
    /// Who uses the microphone, on a clock of the sensor's own.
    senses: Senses,
    calls: Calls,
    sense_clock: Duration,
    /// When the card or the Draft in the alert's place was last touched.
    touched: Option<Instant>,
    /// The morning card's moments while it is up, and while it waits under an alert.
    card: Option<Vec<String>>,
    under: Option<Vec<String>>,
    /// What the alert on screen names, and whether it takes clicks only.
    up: Vec<String>,
    clicks: bool,
    while_away: bool,
    /// Its words, and what a Join of it answers.
    says: Option<hyperme_core::alerts::Words>,
    joins: Vec<String>,
    marks: Vec<String>,
    /// The moments that asked for a mark as they waited.
    asked: Vec<String>,
    again: Option<Duration>,
}

impl Mac {
    /// Planned at `from`, with somebody at the Mac.
    fn new(tasks: Vec<Task>, meetings: Vec<Meeting>, from: UtcDateTime) -> Mac {
        let mut mac = Mac {
            speaker: Speaker::default(),
            rows: Vec::new(),
            tasks,
            meetings,
            conditions: Conditions::default(),
            now: from,
            instant: Instant::now(),
            input: Input::default(),
            senses: Senses::new(Duration::ZERO),
            calls: Calls::default(),
            sense_clock: Duration::ZERO,
            touched: None,
            card: None,
            under: None,
            up: Vec::new(),
            clicks: false,
            while_away: false,
            says: None,
            joins: Vec::new(),
            marks: Vec::new(),
            asked: Vec::new(),
            again: None,
        };
        mac.ask();
        mac
    }

    fn ask(&mut self) {
        let rules = Rules::default();
        let wanted = alerts::wanted(&self.tasks, &self.meetings, &self.rows, &Utc, &rules);
        self.rows = reconcile(&self.rows, &wanted, self.now);
        let open =
            |key: &String| (self.rows.iter()).any(|r| r.key == *key && r.state == State::Open);
        self.asked.retain(open);
        // Again until nothing changes, as the app does after each show.
        for _ in 0..6 {
            let mut conditions = self.conditions;
            conditions.call = self.calls.at(self.sense_clock);
            if let Some(touched) = self.touched {
                let left = self.instant - touched;
                // The alert took its place.
                conditions.place = match conditions.place {
                    _ if !self.up.is_empty() => Place::Free,
                    Place::Card { .. } => Place::Card { untouched: left },
                    Place::Draft { editing, .. } => Place::Draft {
                        untouched: left,
                        editing,
                    },
                    place => place,
                };
            }
            let now = Now {
                conditions,
                at: self.now,
                instant: self.instant,
                input: self.input,
            };
            let up = self.card.as_ref().unwrap_or(&self.up);
            let said = (self.speaker).say(&self.rows, &self.tasks, &self.meetings, up, &now);
            for key in &said.let_go {
                self.rows = close(&self.rows, key, State::LetGo, self.now);
            }
            // One mark for each to-do, whichever of its moments it is, as the app keeps them.
            self.marks
                .retain(|m| !said.unmark.iter().any(|key| about(key) == *m));
            // A moment asks for its mark once as it waits, however often this is asked.
            for key in said.mark.iter().filter(|key| !said.let_go.contains(key)) {
                assert!(!self.asked.contains(key), "{key} was marked twice");
                self.asked.push(key.clone());
            }
            for mark in said.mark.iter().map(|key| about(key)) {
                if !self.marks.contains(&mark) {
                    self.marks.push(mark);
                }
            }
            let shown = said.alert.as_ref();
            self.says = shown.map(|v| words(v, said.while_away, self.now, &Utc));
            self.joins = shown.map(joins).unwrap_or_default();
            let keys = said.alert.map(|v| v.keys).unwrap_or_default();
            (self.clicks, self.while_away, self.again) = (said.clicks, said.while_away, said.again);
            if self.card.is_some() {
                if !said.over && keys.is_empty() {
                    return;
                }
                // It had its time, or an alert took its place.
                self.under = self.card.take().filter(|_| !said.over);
                self.conditions.place = Place::Free;
                self.conditions.morning_due = self.under.is_some();
                self.up = keys;
                continue;
            }
            if keys.is_empty() && !self.up.is_empty() && self.under.is_some() {
                self.up.clear();
                self.card_up(self.under.clone());
                continue;
            }
            if std::mem::replace(&mut self.up, keys.clone()) == keys {
                return;
            }
        }
        panic!("it never settles");
    }

    /// Time passes with somebody at the Mac, a second at a time, asked only when the app would be.
    fn wait(&mut self, seconds: u64) {
        for _ in 0..seconds {
            self.now += SignedDuration::SECOND;
            self.instant += Duration::from_secs(1);
            self.sense_clock += Duration::from_secs(1);
            let came = self.rows.iter().any(|r| r.at == self.now);
            self.again = (self.again).map(|left| left.saturating_sub(Duration::from_secs(1)));
            if came || self.again == Some(Duration::ZERO) {
                self.ask();
            }
        }
    }

    /// The same with nobody there.
    fn alone(&mut self, seconds: u64) {
        for _ in 0..seconds {
            self.input.any += Duration::from_secs(1);
            self.input.key += Duration::from_secs(1);
            self.wait(1);
        }
    }

    fn card_up(&mut self, moments: Option<Vec<String>>) {
        (self.card, self.under) = (moments, None);
        self.conditions.place = Place::Morning;
        self.conditions.morning_due = false;
    }

    /// The morning card rises, with the to-dos that wait.
    fn card_rises(&mut self) {
        self.card_up(Some(waiting_todos(&self.rows, self.now)));
        self.ask();
    }

    /// The user pressed something about `keys`: closed, and their marks go, as the app does.
    fn answer(&mut self, keys: Vec<String>) {
        for key in keys {
            self.rows = close(&self.rows, &key, State::Answered, self.now);
            self.marks.retain(|mark| *mark != about(&key));
        }
        self.ask();
    }

    /// Another app takes the microphone now, or lets it go; `None`: it cannot be read. Asked only
    /// when that is news, as the app is.
    fn microphone(&mut self, taken: Option<bool>) {
        let other = ProcessUse {
            pid: 7,
            bundle_id: Some("com.example.Talk".into()),
            ours: false,
            microphone: taken == Some(true),
            sound: true,
        };
        let read = taken.map(|_| std::slice::from_ref(&other));
        (self.senses).read(self.sense_clock, Cause::ListChanged, read);
        if (self.calls).hear(self.senses.reading(), self.sense_clock) {
            self.ask();
        }
    }

    /// `place` is on screen, touched just now.
    fn touch(&mut self, place: Place) {
        self.touched = Some(self.instant);
        self.set(|c| c.place = place);
    }

    fn set(&mut self, change: impl FnOnce(&mut Conditions)) {
        change(&mut self.conditions);
        self.ask();
    }

    /// The titles the alert names.
    fn names(&self) -> Vec<&str> {
        let of = |key: &String| {
            let task = hyperme_core::alerts::task_of(key);
            (self.tasks.iter().find(|t| Some(t.id) == task))
                .map(|t| t.title.as_str())
                .or_else(|| {
                    let about = |m: &&Meeting| hyperme_core::alerts::is_about(m, key);
                    self.meetings.iter().find(about).map(|m| m.title.as_str())
                })
                .unwrap()
        };
        self.up.iter().map(of).collect()
    }

    /// Its title and what is under it.
    fn says(&self) -> (&str, &str) {
        let words = self.says.as_ref().expect("an alert is up");
        (&words.title, &words.detail)
    }

    fn open(&self) -> usize {
        self.rows.iter().filter(|r| r.state == State::Open).count()
    }
}

fn three() -> Vec<Task> {
    vec![
        put_off(1, "Call Ana", 9, 0),
        put_off(2, "Send the budget", 9, 30),
        todo(3, "Book the ferry", Some((9, 45))),
    ]
}

/// AC-6 (R-11, R-6): what came with the lid shut is one alert on return, once, and it has its whole
/// minute then. Nothing shows, and nothing is let go, before the unlock.
#[test]
fn what_came_with_the_lid_shut_speaks_on_return() {
    let mut mac = Mac::new(three(), Vec::new(), at(8, 50));
    mac.set(|c| c.away = true);
    // The Mac sleeps: no timer runs. It wakes at 10:00, still locked, for a while.
    mac.now = at(10, 0);
    mac.ask();
    mac.wait(300);
    assert!(mac.up.is_empty());
    assert_eq!(mac.open(), 3);
    mac.set(|c| c.away = false);
    assert_eq!(
        mac.names(),
        ["Call Ana", "Send the budget", "Book the ferry"]
    );
    assert_eq!(
        mac.says(),
        (
            "While you were away",
            "Call Ana 09:00, Send the budget 09:30, and 1 more"
        )
    );
    mac.wait(59);
    assert_eq!(mac.up.len(), 3);
    mac.wait(1);
    assert!(mac.up.is_empty());
    assert_eq!((mac.open(), mac.marks.len()), (0, 3));
    mac.wait(3600);
    assert!(mac.up.is_empty(), "once");
}

/// AC-6: locked with the alert up, it goes, and is back for what is left of its time.
#[test]
fn a_lock_cuts_the_alert_short_and_loses_nothing() {
    let mut mac = Mac::new(vec![put_off(1, "Call Ana", 9, 0)], Vec::new(), at(8, 59));
    mac.wait(60);
    assert_eq!(mac.names(), ["Call Ana"]);
    assert!(!mac.while_away);
    mac.wait(20);
    mac.set(|c| c.away = true);
    assert!(mac.up.is_empty());
    mac.wait(500);
    mac.set(|c| c.away = false);
    mac.wait(39);
    assert_eq!(mac.names(), ["Call Ana"]);
    mac.wait(1);
    assert!(mac.up.is_empty());
}

/// AC-6 (R-11): HyperMe was closed when the time came: the rows are all it has at the next start.
#[test]
fn what_came_with_hyperme_closed_speaks_at_the_start() {
    let before = Mac::new(three(), Vec::new(), at(8, 50));
    let mut after = Mac::new(three(), Vec::new(), at(8, 50));
    after.speaker = Speaker::default();
    after.rows = before.rows;
    after.now = at(10, 0);
    after.ask();
    assert_eq!(after.up.len(), 3);
    assert!(after.while_away);
}

/// AC-6: a meeting that ended meanwhile is not named, and neither is a to-do done elsewhere.
#[test]
fn what_no_longer_applies_is_not_named() {
    let ended = meeting("e1", "Weekly planning", at(9, 0));
    let running = meeting("e2", "Budget review", at(9, 50));
    let mut mac = Mac::new(three(), vec![ended, running], at(8, 50));
    mac.set(|c| c.away = true);
    mac.now = at(10, 0);
    mac.tasks[1].status = Status::Done;
    mac.set(|c| c.away = false);
    assert_eq!(mac.names(), ["Call Ana", "Book the ferry", "Budget review"]);
}

/// AC-11 (R-6): during a dictation, with the quick panel open and under another card only the mark
/// shows; when it is over, one alert with all that waits.
#[test]
fn everything_held_rises_as_one() {
    let holds: [fn(&mut Conditions, bool); 4] = [
        |c, on| c.busy = on,
        |c, on| c.dragging = on,
        |c, on| c.panel_open = on,
        |c, on| {
            let untouched = Duration::ZERO;
            c.place = if on {
                Place::Card { untouched }
            } else {
                Place::Free
            };
        },
    ];
    for hold in holds {
        let mut mac = Mac::new(three(), Vec::new(), at(8, 50));
        mac.set(|c| hold(c, true));
        mac.wait(3600);
        assert!(mac.up.is_empty());
        assert_eq!((mac.open(), mac.marks.len()), (3, 3));
        mac.set(|c| hold(c, false));
        assert_eq!(mac.up.len(), 3);
        // Seen and answered, no mark is left.
        for key in mac.up.clone() {
            mac.rows = close(&mac.rows, &key, State::Answered, mac.now);
        }
        mac.ask();
        assert!(mac.up.is_empty());
        assert!(mac.marks.is_empty(), "{:?}", mac.marks);
    }
}

/// AC-11 (R-9): a dictation leaves the alert up and stops its time.
#[test]
fn a_dictation_stops_the_time_of_an_alert_that_is_up() {
    let tasks = vec![
        put_off(1, "Call Ana", 9, 0),
        put_off(2, "Send the budget", 9, 1),
    ];
    let mut mac = Mac::new(tasks, Vec::new(), at(8, 59));
    mac.wait(80);
    mac.set(|c| c.busy = true);
    mac.wait(300);
    assert_eq!(mac.names(), ["Call Ana"], "it stays, and nothing joins it");
    mac.set(|c| c.busy = false);
    assert_eq!(mac.names(), ["Call Ana", "Send the budget"]);
    mac.wait(40);
    assert_eq!(mac.names(), ["Send the budget"]);
}

/// AC-11 (R-6, R-13): so does dragging Hyper; but no key went to an app, so the alert that rises
/// after it has its keys, as one that was up keeps them.
#[test]
fn a_drag_stops_the_time_and_leaves_the_keys() {
    let mut mac = Mac::new(three(), Vec::new(), at(8, 59));
    mac.set(|c| c.dragging = true);
    mac.wait(120);
    assert!(mac.up.is_empty());
    mac.set(|c| c.dragging = false);
    assert_eq!((mac.names().len(), mac.clicks), (1, false));
    mac.wait(20);
    mac.set(|c| c.dragging = true);
    mac.wait(300);
    assert_eq!((mac.names().len(), mac.clicks), (1, false));
    mac.set(|c| c.dragging = false);
    mac.wait(39);
    assert!(!mac.up.is_empty());
    mac.wait(1);
    assert!(mac.up.is_empty());
}

/// AC-20 (R-24): while the choices of Later are open the minute stops and nothing joins the alert;
/// closed, it has the time it had left, its keys, and what came meanwhile.
#[test]
fn the_choices_stop_the_time() {
    let tasks = vec![
        put_off(1, "Call Ana", 9, 0),
        put_off(2, "Send the budget", 9, 1),
    ];
    let mut mac = Mac::new(tasks, Vec::new(), at(8, 59));
    mac.wait(80);
    mac.set(|c| c.choosing = true);
    mac.wait(300);
    assert_eq!((mac.names(), mac.clicks), (vec!["Call Ana"], false));
    mac.set(|c| c.choosing = false);
    assert_eq!(mac.names(), ["Call Ana", "Send the budget"]);
    assert!(!mac.clicks);
    mac.wait(40);
    assert_eq!(mac.names(), ["Send the budget"]);
}

/// AC-22 (R-7, R-23): Later puts off every to-do shown and answers nothing: the meeting beside them
/// stays up, has only the time it had left once the Done card is gone, and the to-dos speak again at
/// their new time.
#[test]
fn later_leaves_the_meeting_its_time() {
    let tasks = vec![
        put_off(1, "Call Ana", 9, 58),
        put_off(2, "Send the budget", 9, 58),
    ];
    let mut mac = Mac::new(
        tasks,
        vec![meeting("e1", "Weekly planning", at(10, 0))],
        at(9, 57),
    );
    mac.wait(80);
    assert_eq!(mac.names().len(), 3);
    mac.tasks = vec![
        put_off(1, "Call Ana", 10, 58),
        put_off(2, "Send the budget", 10, 58),
    ];
    // The Done card stands in the alert's place.
    mac.up.clear();
    mac.touch(Place::Card {
        untouched: Duration::ZERO,
    });
    mac.wait(5);
    assert!(mac.up.is_empty());
    mac.touched = None;
    mac.set(|c| c.place = Place::Free);
    assert_eq!(mac.names(), ["Weekly planning"]);
    mac.wait(39);
    assert_eq!(mac.names(), ["Weekly planning"]);
    mac.wait(1);
    assert!(mac.up.is_empty());
    mac.wait(3565);
    assert_eq!(mac.names().len(), 2, "at 10:58, the two put off");
}

/// AC-7 (R-13): with nobody there the alert stays, whatever joins it, and its minute starts with
/// the first input; a key as that first input leaves it click-only, the pointer gives it its keys.
#[test]
fn an_alert_waits_for_someone() {
    for first_is_a_key in [true, false] {
        let mut mac = Mac::new(three(), Vec::new(), at(8, 50));
        mac.alone(599);
        assert!(mac.up.is_empty());
        mac.alone(1);
        assert_eq!(mac.names(), ["Call Ana"]);
        mac.alone(2700);
        assert_eq!(mac.up.len(), 3);
        assert!(mac.clicks);
        assert_eq!(mac.open(), 3);
        mac.input.any = Duration::ZERO;
        if first_is_a_key {
            mac.input.key = Duration::ZERO;
        }
        mac.wait(10);
        assert_eq!(mac.clicks, first_is_a_key);
        mac.wait(60);
        assert!(mac.up.is_empty());
        assert_eq!(mac.open(), 0);
    }
}

/// AC-7: with someone at the Mac a minute before, the first ↵ answers it.
#[test]
fn somebody_who_only_reads_is_there() {
    let mut mac = Mac::new(vec![put_off(1, "Call Ana", 9, 0)], Vec::new(), at(8, 59));
    mac.alone(60);
    assert_eq!((mac.up.len(), mac.clicks), (1, false));
    mac.alone(60);
    assert!(mac.up.is_empty(), "its time ran from the start");
}

/// AC-35 (R-13): up during a dictation, or risen within 30 seconds after one, it takes clicks only
/// until it goes; 40 seconds after, it takes keys.
#[test]
fn after_a_dictation_clicks_only() {
    for (gap, clicks) in [(0, true), (20, true), (40, false)] {
        let mut mac = Mac::new(vec![put_off(1, "Call Ana", 9, 0)], Vec::new(), at(8, 59));
        mac.set(|c| c.busy = true);
        mac.wait(60 - gap);
        mac.set(|c| c.busy = false);
        mac.wait(gap);
        assert_eq!((mac.up.len(), mac.clicks), (1, clicks), "{gap} s after");
        mac.wait(50);
        assert_eq!((mac.up.len(), mac.clicks), (1, clicks), "until it goes");
    }
    let mut mac = Mac::new(vec![put_off(1, "Call Ana", 9, 0)], Vec::new(), at(8, 59));
    mac.wait(65);
    assert!(!mac.clicks);
    mac.set(|c| c.busy = true);
    mac.set(|c| c.busy = false);
    mac.wait(40);
    assert_eq!((mac.up.len(), mac.clicks), (1, true));
}

/// AC-11 (R-9): opening Today with the alert up, also when the panel already took its place, lets go
/// what it showed; closing the panel without that brings it back.
#[test]
fn a_look_at_today_lets_go_what_was_shown() {
    for looks in [true, false] {
        let mut mac = Mac::new(vec![put_off(1, "Call Ana", 9, 0)], Vec::new(), at(8, 59));
        mac.wait(80);
        mac.set(|c| c.panel_open = true);
        assert!(mac.up.is_empty());
        if looks {
            for key in mac.speaker.looked(None) {
                mac.rows = close(&mac.rows, &key, State::LetGo, mac.now);
            }
        }
        mac.set(|c| c.panel_open = false);
        assert_eq!(mac.up.is_empty(), looks);
        if !looks {
            mac.wait(39);
            assert_eq!(mac.up.len(), 1);
            mac.wait(1);
            assert!(mac.up.is_empty());
        }
        assert!(
            mac.speaker.looked(None).is_empty(),
            "nothing it no longer shows"
        );
    }
}

/// AC-34 (R-70): with nothing up, nothing is asked again, however much waits or is to come.
#[test]
fn nothing_up_asks_for_nothing() {
    let mut mac = Mac::new(three(), Vec::new(), at(8, 50));
    assert_eq!(mac.again, None);
    mac.set(|c| c.away = true);
    mac.now = at(10, 0);
    mac.ask();
    assert_eq!(mac.again, None);
}

/// AC-1, AC-12 (R-10): what one to-do says at each of its moments; one put off is "Back now", which
/// until this slice came and said nothing.
#[test]
fn what_one_todo_says() {
    let mut mac = Mac::new(
        vec![todo(1, "Call Ana", Some((16, 0)))],
        Vec::new(),
        at(15, 49),
    );
    mac.wait(60);
    assert_eq!(mac.says(), ("Call Ana", "Due at 16:00 · in 10 min"));
    mac.wait(600);
    assert_eq!(mac.says(), ("Call Ana", "Due at 16:00 · now"));

    let mut mac = Mac::new(vec![put_off(1, "Call Ana", 9, 0)], Vec::new(), at(8, 59));
    mac.wait(60);
    assert_eq!(mac.says(), ("Call Ana", "Back now"));

    let mut mac = Mac::new(
        vec![todo(1, "Call Ana", Some((16, 0)))],
        Vec::new(),
        at(15, 40),
    );
    mac.set(|c| c.away = true);
    mac.now = at(17, 5);
    mac.set(|c| c.away = false);
    assert_eq!(mac.says(), ("Call Ana", "Due at 16:00"));
    mac.set(|c| c.away = true);
    mac.now = at(17, 5) + SignedDuration::DAY;
    mac.set(|c| c.away = false);
    assert_eq!(mac.says(), ("Call Ana", "Due Fri 27, 16:00"));
}

/// AC-6, AC-27 (R-7, R-8, R-10): the calendar's own reminder speaks; then a meeting about to start
/// comes first with the rest under it, and its Join answers it alone: the rest stays up.
#[test]
fn a_mixed_alert() {
    let mut planning = meeting("e1", "Weekly planning", at(10, 0));
    planning.popups = vec![30];
    let tasks = vec![
        put_off(1, "Call Ana", 9, 58),
        put_off(2, "Send the whole budget to everyone", 9, 58),
    ];
    let mut mac = Mac::new(tasks, vec![planning], at(9, 29));
    mac.wait(60);
    assert_eq!(mac.says(), ("Weekly planning in 30 min", "10:00–10:30"));
    assert!(mac.joins.is_empty());
    mac.wait(1680);
    assert_eq!(
        mac.says(),
        (
            "Weekly planning in 2 min",
            "10:00–10:30\nAlso: Call Ana, Send the whole…"
        )
    );
    assert_eq!(mac.joins.len(), 1);
    assert_eq!(mac.marks.len(), 1, "the calendar's reminder was let go");
    mac.answer(mac.joins.clone());
    assert_eq!(mac.says(), ("2 to-dos", "Call Ana, Send the whole…"));
    assert!(mac.marks.is_empty(), "he joined it: {:?}", mac.marks);
}

/// AC-11 (R-6), costly failure: held while Hyper works on something asked for, it is looked at again
/// by itself, for a work that ends with nothing to show; with nothing waiting, it is not.
#[test]
fn held_by_work_it_looks_again() {
    let mut mac = Mac::new(vec![put_off(1, "Call Ana", 9, 0)], Vec::new(), at(8, 59));
    mac.set(|c| c.working = true);
    assert_eq!(mac.again, None);
    mac.wait(70);
    assert!(mac.up.is_empty());
    // It ends, and nobody says so.
    mac.conditions.working = false;
    mac.wait(10);
    assert_eq!(mac.names(), ["Call Ana"]);
}

const CARD: Place = Place::Card {
    untouched: Duration::ZERO,
};

const DRAFT: Place = Place::Draft {
    untouched: Duration::ZERO,
    editing: false,
};

/// AC-11 (R-6), costly failure: a card nobody touched for 2 minutes gives way by itself, to
/// everything that waits, and one touched meanwhile 2 minutes after that.
#[test]
fn a_card_left_alone_gives_way() {
    let mut mac = Mac::new(vec![put_off(1, "Call Ana", 9, 0)], Vec::new(), at(8, 59));
    mac.touch(CARD);
    assert_eq!(mac.again, None, "nothing waits behind it");
    mac.wait(60);
    assert!(mac.up.is_empty());
    assert_eq!(
        mac.again,
        Some(Duration::from_secs(60)),
        "one wait, no poll"
    );
    mac.wait(50);
    // Touched: the app does not ask for that.
    mac.touched = Some(mac.instant);
    mac.wait(119);
    assert!(mac.up.is_empty());
    mac.wait(1);
    assert_eq!(mac.names(), ["Call Ana"]);
}

/// AC-11 (R-6), costly failure: a Draft gives way to a meeting to join and to nothing else, and
/// never with its Edit form open.
#[test]
fn a_draft_left_alone_gives_way_to_a_join_only() {
    let mut budget = meeting("e1", "Budget review", at(10, 0));
    budget.popups = vec![30];
    let tasks = vec![put_off(1, "Call Ana", 9, 0)];
    let mut mac = Mac::new(tasks, vec![budget], at(8, 59));
    mac.touch(DRAFT);
    mac.wait(3500);
    assert!(
        mac.up.is_empty(),
        "a to-do and the calendar's reminder wait"
    );
    assert_eq!(mac.again, None);
    // Touched a minute before the time to join.
    mac.touch(DRAFT);
    mac.wait(119);
    assert!(mac.up.is_empty());
    mac.set(|c| c.draft_parked = true);
    mac.wait(1);
    assert_eq!(mac.names(), ["Budget review"], "the to-do is not named");
    assert_eq!(mac.joins.len(), 1);

    let mut mac = Mac::new(
        Vec::new(),
        vec![meeting("e1", "Budget review", at(10, 0))],
        at(9, 50),
    );
    mac.touch(Place::Draft {
        untouched: Duration::ZERO,
        editing: true,
    });
    mac.wait(900);
    assert!(mac.up.is_empty());
    assert_eq!(mac.again, None);
    // Its form was closed.
    mac.touch(DRAFT);
    mac.wait(120);
    assert_eq!(mac.names(), ["Budget review"]);
}

/// AC-9 (R-12): with the card about to rise on return, the to-dos get no alert of their own: the
/// card is it. It has their minute, and then they are let go.
#[test]
fn the_morning_card_is_the_to_dos_alert() {
    let mut mac = Mac::new(three(), Vec::new(), at(8, 50));
    mac.set(|c| (c.away, c.morning_due) = (true, true));
    mac.now = at(10, 0);
    mac.set(|c| c.away = false);
    assert!(mac.up.is_empty());
    mac.card_rises();
    assert_eq!(mac.card.as_ref().unwrap().len(), 3);
    assert_eq!((mac.clicks, mac.open()), (false, 3));
    mac.wait(59);
    assert!(mac.card.is_some());
    mac.wait(1);
    assert!(mac.card.is_none() && mac.up.is_empty());
    assert_eq!((mac.open(), mac.marks.len()), (0, 3));
}

/// AC-9 (R-12, R-13), costly failure: risen with nobody there, the card lets nothing go until
/// somebody comes; and cut short, its to-dos speak in an alert.
#[test]
fn a_card_nobody_sees_lets_nothing_go() {
    let mut mac = Mac::new(three(), Vec::new(), at(8, 50));
    mac.set(|c| c.morning_due = true);
    mac.input.any = Duration::from_secs(300);
    mac.input.key = mac.input.any;
    mac.now = at(9, 32);
    mac.card_rises();
    mac.alone(1800);
    assert_eq!(mac.card.as_ref().map(Vec::len), Some(2));
    assert_eq!((mac.clicks, mac.open()), (true, 3));
    mac.input = Input::default();
    mac.wait(40);
    assert_eq!(mac.open(), 3);
    // Something else took its place.
    mac.card = None;
    mac.set(|c| c.place = Place::Free);
    assert_eq!(mac.up.len(), 3, "the one that came while it was up too");
}

/// AC-9 (R-12): a meeting takes the card's place and the card is back after it, with what was left
/// of its time; a to-do whose time comes meanwhile waits until the card has gone.
#[test]
fn a_meeting_takes_the_cards_place() {
    let tasks = vec![put_off(1, "Call Ana", 9, 0), put_off(2, "Book", 9, 21)];
    let mut mac = Mac::new(
        tasks,
        vec![meeting("e1", "Budget review", at(9, 22))],
        at(8, 59),
    );
    mac.set(|c| c.away = true);
    mac.now = at(9, 19);
    mac.conditions.away = false;
    mac.card_rises();
    mac.wait(20);
    mac.now = at(9, 21);
    mac.ask();
    assert_eq!(mac.names(), ["Budget review"]);
    assert_eq!((mac.joins.len(), mac.open()), (1, 3));
    mac.answer(mac.joins.clone());
    assert!(mac.up.is_empty());
    assert_eq!(mac.card.as_ref().map(Vec::len), Some(1));
    mac.wait(39);
    assert_eq!(mac.open(), 2);
    mac.wait(1);
    assert!(mac.card.is_none());
    assert_eq!(mac.names(), ["Book"]);
}

/// AC-9 (R-12), costly failure: a card that has not risen a minute after it could holds no to-do
/// back; and one that rose before a reminder's hour leaves it its alert.
#[test]
fn a_card_that_does_not_rise_holds_nothing_back() {
    let mut mac = Mac::new(three(), Vec::new(), at(8, 50));
    mac.set(|c| (c.away, c.morning_due) = (true, true));
    mac.now = at(10, 0);
    mac.set(|c| c.away = false);
    assert_eq!(mac.again, Some(Duration::from_secs(60)));
    mac.wait(59);
    assert!(mac.up.is_empty());
    mac.wait(1);
    assert_eq!(mac.up.len(), 3);
    mac.wait(30);
    assert_eq!(mac.up.len(), 3, "it stays");

    let mut mac = Mac::new(vec![put_off(1, "Call Ana", 9, 0)], Vec::new(), at(8, 0));
    mac.card_rises();
    assert_eq!(mac.card, Some(Vec::new()));
    // It went back into the dot by itself.
    mac.card = None;
    mac.set(|c| c.place = Place::Free);
    mac.wait(3600);
    assert_eq!(mac.names(), ["Call Ana"]);
}

/// AC-9 (R-6, R-12), costly failure: a text left alone holds the place of a morning card that never
/// rises. It counts as free after its 2 minutes, so the to-dos wait one more and then speak.
#[test]
fn a_card_left_alone_does_not_hold_the_to_dos_for_good() {
    let mut mac = Mac::new(vec![put_off(1, "Call Ana", 9, 0)], Vec::new(), at(8, 59));
    mac.touch(CARD);
    mac.set(|c| c.morning_due = true);
    mac.wait(119 + 60);
    assert!(mac.up.is_empty());
    mac.wait(1);
    assert_eq!(mac.names(), ["Call Ana"]);
}

/// AC-9 (R-12), costly failure: a to-do that an update takes off the morning card is no longer its
/// alert's. It lights its mark, nothing lets it go with the card, and it alerts after.
#[test]
fn a_to_do_the_card_no_longer_shows_speaks_after_it() {
    let mut mac = Mac::new(three(), Vec::new(), at(8, 50));
    mac.set(|c| c.morning_due = true);
    mac.now = at(10, 0);
    mac.card_rises();
    mac.wait(20);
    let gone = mac.card.as_mut().unwrap().pop().unwrap();
    mac.ask();
    assert_eq!(mac.marks, [about(&gone)]);
    mac.wait(40);
    assert!(mac.card.is_none());
    assert_eq!((mac.names().len(), mac.up.clone()), (1, vec![gone]));
}

/// AC-34 (R-70): with 200 to-dos and none due, what decides the alert asks for no time of its own:
/// only the scheduler's timer is left (`scheduler::idle_reads_nothing`).
#[test]
fn nothing_due_asks_for_no_time() {
    let tasks = (0..200)
        .map(|i| todo(i, "Call Ana", Some((14 + (i / 60) as u8, (i % 60) as u8))))
        .collect();
    let mut mac = Mac::new(tasks, Vec::new(), at(9, 0));
    mac.set(|c| c.away = false);
    assert_eq!((mac.up.len(), mac.again), (0, None));
}

/// AC-32 (R-60), costly failure: in a call a to-do shows only its mark, a meeting rises at once, and
/// when one has waited an hour all of them rise. One that comes later waits its own hour.
#[test]
fn a_call_holds_the_to_dos_for_an_hour() {
    let tasks = vec![
        put_off(1, "Call Ana", 9, 0),
        put_off(2, "Send the budget", 9, 30),
        put_off(3, "Book the ferry", 10, 5),
    ];
    let planning = meeting("e1", "Weekly planning", at(9, 40));
    let mut mac = Mac::new(tasks, vec![planning], at(8, 50));
    mac.microphone(Some(false));
    mac.microphone(Some(true));
    mac.wait(600);
    assert!(mac.up.is_empty());
    assert_eq!(mac.marks, ["task:1"]);
    assert_eq!(mac.again, Some(Duration::from_secs(3600)));
    mac.wait(38 * 60);
    assert_eq!(mac.names(), ["Weekly planning"]);
    mac.answer(mac.up.clone());
    mac.wait(22 * 60 - 1);
    assert!(mac.up.is_empty());
    mac.wait(1);
    assert_eq!(mac.names(), ["Call Ana", "Send the budget"]);
    mac.wait(59);
    assert_eq!(mac.up.len(), 2);
    mac.wait(1);
    assert!(mac.up.is_empty());
    mac.wait(64 * 60 - 1);
    assert!(mac.up.is_empty());
    mac.wait(1);
    assert_eq!(mac.names(), ["Book the ferry"], "at 11:05");
}

/// AC-32 (R-60): the to-dos an hour brought up have their minute, also once the one that waited it
/// is done.
#[test]
fn what_an_hour_brought_up_stays() {
    let mut mac = Mac::new(three(), Vec::new(), at(8, 50));
    mac.microphone(Some(false));
    mac.microphone(Some(true));
    mac.wait(4200);
    assert_eq!(mac.up.len(), 3);
    mac.wait(20);
    mac.tasks[0].status = Status::Done;
    mac.ask();
    assert_eq!(mac.names(), ["Send the budget", "Book the ferry"]);
    mac.wait(39);
    assert_eq!(mac.up.len(), 2);
    mac.wait(1);
    assert!(mac.up.is_empty());
}

/// AC-32 (R-60): the hour of a to-do that already waited counts from the start of the call, and
/// goes on through a time when nothing can be read, which holds nothing.
#[test]
fn the_hour_counts_from_the_call_and_outlives_the_unreadable() {
    let mut mac = Mac::new(vec![put_off(1, "Call Ana", 9, 0)], Vec::new(), at(8, 50));
    mac.set(|c| c.away = true);
    mac.microphone(Some(false));
    mac.wait(1800);
    mac.microphone(Some(true));
    mac.wait(600);
    mac.set(|c| c.away = false);
    assert!(mac.up.is_empty(), "9:30, ten minutes into the call");
    assert_eq!(mac.again, Some(Duration::from_secs(3000)));
    mac.microphone(None);
    assert_eq!(mac.names(), ["Call Ana"]);
    mac.wait(5);
    mac.microphone(Some(true));
    mac.wait(29);
    assert_eq!(mac.names(), ["Call Ana"]);
    mac.wait(1);
    assert!(mac.up.is_empty(), "a call again");
    mac.wait(3000 - 36);
    assert!(mac.up.is_empty());
    mac.wait(1);
    assert_eq!(mac.names(), ["Call Ana"], "at 10:20");
}

/// AC-32 (R-60), costly failure: an alert of to-dos that is up goes when the microphone has been in
/// use for 30 seconds, with no reading to say so, and has the rest of its minute after the call. The
/// meeting beside it stays.
#[test]
fn an_alert_that_is_up_goes_when_a_call_starts() {
    let planning = meeting("e1", "Weekly planning", at(9, 2));
    let tasks = vec![put_off(1, "Call Ana", 9, 0)];
    let mut mac = Mac::new(tasks.clone(), vec![planning], at(8, 59));
    mac.microphone(Some(false));
    mac.wait(70);
    assert_eq!(mac.names(), ["Weekly planning", "Call Ana"]);
    mac.microphone(Some(true));
    mac.wait(29);
    assert_eq!(mac.up.len(), 2);
    mac.wait(1);
    assert_eq!(mac.names(), ["Weekly planning"]);
    assert_eq!(mac.marks, ["task:1"]);
    mac.answer(mac.up.clone());
    mac.microphone(Some(false));
    assert_eq!(mac.names(), ["Call Ana"]);
    mac.wait(19);
    assert_eq!(mac.names(), ["Call Ana"]);
    mac.wait(1);
    assert!(mac.up.is_empty());

    // With the choices of Later open, or dictating, once that ends.
    let holds: [fn(&mut Conditions, bool); 2] = [|c, on| c.choosing = on, |c, on| c.busy = on];
    for hold in holds {
        let mut mac = Mac::new(tasks.clone(), Vec::new(), at(8, 59));
        mac.microphone(Some(false));
        mac.wait(60);
        mac.set(|c| hold(c, true));
        mac.microphone(Some(true));
        mac.wait(120);
        assert_eq!(mac.names(), ["Call Ana"]);
        mac.set(|c| hold(c, false));
        assert!(mac.up.is_empty());
        assert_eq!(mac.open(), 1);
    }
}

/// AC-32 (R-60): a call that ends with the Mac locked leaves the to-do for the return.
#[test]
fn a_call_that_ends_locked_leaves_the_to_dos_for_the_return() {
    let mut mac = Mac::new(vec![put_off(1, "Call Ana", 9, 0)], Vec::new(), at(8, 50));
    mac.microphone(Some(false));
    mac.microphone(Some(true));
    mac.wait(900);
    mac.set(|c| c.away = true);
    mac.microphone(Some(false));
    mac.wait(3600);
    assert_eq!((mac.up.len(), mac.open()), (0, 1));
    mac.set(|c| c.away = false);
    assert_eq!(mac.names(), ["Call Ana"]);
}

/// AC-32 (R-9): Today opened while only a call holds the to-dos lets them go; not while something
/// else holds them too.
#[test]
fn today_lets_go_what_only_a_call_holds() {
    let mut mac = Mac::new(vec![put_off(1, "Call Ana", 9, 0)], Vec::new(), at(8, 50));
    mac.microphone(Some(false));
    mac.microphone(Some(true));
    mac.wait(900);
    mac.set(|c| c.busy = true);
    assert!(mac.speaker.looked(None).is_empty());
    mac.set(|c| c.busy = false);
    // The quick panel's To do is Today too: it takes the place first.
    mac.set(|c| c.panel_open = true);
    // What a press on Open Today keeps until Today is on screen.
    assert_eq!(mac.speaker.shown().len(), 1);
    assert_eq!(mac.speaker.looked(None).len(), 1);
}
