//! Spec 1291, slices 1 and 2: which moments a to-do and a meeting have, what a plan does to those
//! already written down, and what an alert shows of them. Tests cite `specs/1291-alerts/spec.md`.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use hyperme_core::alerts::{
    self, Airtime, Call, Calls, Conditions, Enter, May, MeetingAlerts, Moment, PAUSE, Place, Row,
    Rules, State, View, follow_zone, join_key, may_say, meetings_ahead, next, next_change,
    only_ahead, paused, reconcile, view,
};
use hyperme_core::call_sense::{Cause, ProcessUse, Senses};
use hyperme_core::schedule::Zone;
use hyperme_core::sync::{Event, Meeting};
use hyperme_core::tasks::{DayRules, Due, Reminder, Source, Status, Task, TaskId, TaskUpdate};
use time::macros::time;
use time::{Date, Month, SignedDuration, Time, UtcDateTime, UtcOffset};

/// Madrid in 2026: +1, and +2 from 29 March 01:00 UTC to 25 October 01:00 UTC.
struct Madrid;

impl Zone for Madrid {
    fn offset_at(&self, at: UtcDateTime) -> UtcOffset {
        let summer = at >= utc(Month::March, 29, 1, 0) && at < utc(Month::October, 25, 1, 0);
        hours(if summer { 2 } else { 1 })
    }
}

/// A zone with one offset all year.
struct Fixed(i8);

impl Zone for Fixed {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        hours(self.0)
    }
}

fn hours(h: i8) -> UtcOffset {
    UtcOffset::from_hms(h, 0, 0).unwrap()
}

fn date(month: Month, day: u8) -> Date {
    Date::from_calendar_date(2026, month, day).unwrap()
}

fn utc(month: Month, day: u8, h: u8, m: u8) -> UtcDateTime {
    UtcDateTime::new(date(month, day), Time::from_hms(h, m, 0).unwrap())
}

/// 27 November 2026 in Madrid (UTC+1).
fn at(h: u8, m: u8) -> UtcDateTime {
    utc(Month::November, 27, h, m) - SignedDuration::HOUR
}

fn due_on(id: TaskId, day: Date, h: u8, m: u8) -> Task {
    Task {
        id,
        title: "Call Ana".into(),
        notes: None,
        status: Status::Open,
        day: None,
        due: Some(Due {
            date: day,
            time: Some(Time::from_hms(h, m, 0).unwrap()),
        }),
        remind: None,
        source: Source::HyperMe,
        created_at: 0,
        arrived_day: day,
        rolled: 0,
        finished_at: None,
        blocked_by: Vec::new(),
        check_date: false,
    }
}

fn due(id: TaskId, h: u8, m: u8) -> Task {
    due_on(id, date(Month::November, 27), h, m)
}

fn meeting(id: &str, start: UtcDateTime) -> Meeting {
    Meeting {
        id: id.into(),
        title: "Weekly planning".into(),
        start,
        end: start + SignedDuration::minutes(30),
        account: "google:work".into(),
        url: None,
        popups: Vec::new(),
    }
}

/// [`alerts::wanted`] and [`alerts::close`] with Settings as they come (R-62).
fn wanted(tasks: &[Task], meetings: &[Meeting], rows: &[Row], zone: &dyn Zone) -> Vec<Moment> {
    alerts::wanted(tasks, meetings, rows, zone, &Rules::default())
}

fn close(rows: &[Row], key: &str, state: State, now: UtcDateTime) -> Vec<Row> {
    alerts::close(rows, key, state, now, Rules::default().lead())
}

/// One plan: what is wanted now against the rows, as the store does it.
fn plan(
    rows: &[Row],
    tasks: &[Task],
    meetings: &[Meeting],
    now: UtcDateTime,
    zone: &dyn Zone,
) -> Vec<Row> {
    reconcile(rows, &wanted(tasks, meetings, rows, zone), now)
}

fn states(rows: &[Row]) -> Vec<(UtcDateTime, State)> {
    let mut states: Vec<_> = rows.iter().map(|r| (r.at, r.state)).collect();
    states.sort_by_key(|(at, _)| *at);
    states
}

/// AC-5 (R-4): a to-do with a day and no hour, with neither, or no longer open plans nothing.
#[test]
fn no_time_no_alert() {
    let mut day_only = due(1, 16, 0);
    day_only.due.as_mut().unwrap().time = None;
    let mut undated = due(2, 16, 0);
    undated.due = None;
    let mut done = due(3, 16, 0);
    done.status = Status::Done;
    assert!(wanted(&[day_only, undated, done], &[], &[], &Madrid).is_empty());
}

/// AC-1 (R-1, R-2): 10 minutes before and at the hour; answered at the first, silent at the
/// second; left alone at the first, it speaks once more and then never.
#[test]
fn ahead_then_on_time_unless_answered() {
    let tasks = [due(1, 16, 0)];
    let rows = plan(&[], &tasks, &[], at(15, 40), &Madrid);
    assert_eq!(
        states(&rows),
        [(at(15, 50), State::Open), (at(16, 0), State::Open)]
    );
    let ahead = next(&rows)[0].key.clone();

    let answered = close(&rows, &ahead, State::Answered, at(15, 51));
    let after = plan(&answered, &tasks, &[], at(15, 51), &Madrid);
    assert_eq!(states(&after), [(at(15, 50), State::Answered)]);

    let left = close(&rows, &ahead, State::LetGo, at(15, 51));
    let after = plan(&left, &tasks, &[], at(15, 51), &Madrid);
    assert_eq!(
        states(&after),
        [(at(15, 50), State::LetGo), (at(16, 0), State::Open)]
    );
    let on_time = next(&after)[0].key.clone();
    let after = close(&after, &on_time, State::LetGo, at(16, 1));
    let after = plan(&after, &tasks, &[], at(17, 0), &Madrid);
    assert!(next(&after).is_empty(), "never a third time");
}

/// AC-2, AC-4 (R-3, R-14): what is already past when it is first planned is let go, except a
/// meeting's join before the meeting starts. An open moment stays open once its time comes.
#[test]
fn planned_late() {
    let rows = plan(&[], &[due(1, 16, 0)], &[], at(15, 55), &Madrid);
    assert_eq!(
        states(&rows),
        [(at(15, 50), State::LetGo), (at(16, 0), State::Open)],
        "set 5 minutes ahead: only at its time"
    );
    let rows = plan(&rows, &[due(1, 16, 0)], &[], at(16, 5), &Madrid);
    assert_eq!(next(&rows).len(), 1, "missed at 16:00, it still waits");

    let rows = plan(&[], &[due(1, 16, 0)], &[], at(18, 0), &Madrid);
    assert!(next(&rows).is_empty(), "past before it was ever planned");

    let soon = [meeting("a", at(10, 0))];
    let rows = plan(&[], &[], &soon, at(9, 59), &Madrid);
    assert_eq!(states(&rows), [(at(9, 58), State::Open)]);
    let rows = plan(&[], &[], &soon, at(10, 1), &Madrid);
    assert_eq!(states(&rows), [(at(9, 58), State::LetGo)]);
}

/// Section 5: an open *ahead* goes at its due time and an open *join* when the meeting ends; an
/// *on time* waits until it is shown.
#[test]
fn an_open_moment_past_its_until_goes() {
    let tasks = [due(1, 10, 0)];
    let meetings = [meeting("a", at(10, 0))];
    let rows = plan(&[], &tasks, &meetings, at(9, 0), &Madrid);
    assert_eq!(next(&rows).len(), 3);
    let rows = plan(&rows, &tasks, &meetings, at(10, 5), &Madrid);
    let open: Vec<_> = next(&rows).iter().map(|r| r.at).collect();
    assert_eq!(open, [at(9, 58), at(10, 0)], "the ahead is over");
    let rows = plan(&rows, &tasks, &meetings, at(10, 30), &Madrid);
    let open: Vec<_> = next(&rows).iter().map(|r| r.at).collect();
    assert_eq!(open, [at(10, 0)], "the meeting ended");
}

/// AC-3 (R-15): a due time beyond a change of clock, and one after the zone moves, alert at their
/// local hour; an hour the clock skips alerts at the first minute after it, one it repeats at the
/// first.
#[test]
fn keeps_the_local_hour() {
    let on_time = |day, h, m, zone: &dyn Zone, now| {
        let rows = plan(&[], &[due_on(1, day, h, m)], &[], now, zone);
        next(&rows).last().unwrap().at
    };
    let october = utc(Month::October, 20, 8, 0);
    assert_eq!(
        on_time(date(Month::October, 26), 9, 0, &Madrid, october),
        utc(Month::October, 26, 8, 0),
        "planned in summer time, due in winter time"
    );
    assert_eq!(
        on_time(date(Month::October, 25), 2, 30, &Madrid, october),
        utc(Month::October, 25, 0, 30),
        "02:30 happens twice"
    );
    assert_eq!(
        on_time(
            date(Month::March, 29),
            2,
            30,
            &Madrid,
            utc(Month::March, 20, 8, 0)
        ),
        utc(Month::March, 29, 1, 0),
        "02:30 does not exist"
    );

    // Flown from Madrid to New York: 16:00 is six hours later, and one row is one row.
    let tasks = [due(1, 16, 0)];
    let rows = plan(&[], &tasks, &[], at(12, 0), &Madrid);
    let moved = plan(&rows, &tasks, &[], at(12, 0), &Fixed(-5));
    assert_eq!(
        states(&moved),
        [
            (utc(Month::November, 27, 20, 50), State::Open),
            (utc(Month::November, 27, 21, 0), State::Open)
        ]
    );
    // Answered in Madrid, it does not speak again at New York's 16:00.
    let ahead = next(&rows)[0].key.clone();
    let answered = close(&rows, &ahead, State::Answered, at(15, 51));
    let moved = plan(&answered, &tasks, &[], at(16, 30), &Fixed(-5));
    assert!(next(&moved).is_empty());
}

/// AC-3: planning twice gives the same rows, also over closed ones and old ones that go.
#[test]
fn planning_twice_changes_nothing() {
    let tasks = [due(1, 9, 0), due(2, 16, 0), due(3, 9, 30)];
    let meetings = [meeting("a", at(10, 0)), meeting("b", at(10, 0))];
    let mut rows = plan(&[], &tasks, &meetings, at(9, 25), &Madrid);
    rows.push(Row {
        key: "task:9:ahead:2026-10-01T09:00".into(),
        at: at(9, 0) - SignedDuration::days(57),
        until: None,
        state: State::Answered,
        closed_at: Some(at(9, 0) - SignedDuration::days(57)),
    });
    let once = plan(&rows, &tasks, &meetings, at(9, 26), &Madrid);
    assert!(
        !once.iter().any(|r| r.key.starts_with("task:9:")),
        "closed 30 days ago"
    );
    assert_eq!(plan(&once, &tasks, &meetings, at(9, 26), &Madrid), once);
}

/// AC-4 (section 5): a moment let go when it was planned goes 30 days later, as an answered one does. Its
/// key names an account and an event, so it must not stay for good.
#[test]
fn one_planned_too_late_goes_after_30_days() {
    let rows = plan(&[], &[], &[meeting("a", at(10, 0))], at(10, 1), &Madrid);
    assert_eq!(states(&rows), [(at(9, 58), State::LetGo)]);
    let later = |days| {
        plan(
            &rows,
            &[],
            &[],
            at(10, 1) + SignedDuration::days(days),
            &Madrid,
        )
    };
    assert_eq!(later(29), rows);
    assert!(later(30).is_empty());
}

/// AC-5 (R-16, R-14): a tick undone at 15:52, and a time changed and set back, are silent for
/// 15:50 and alert at 16:00.
#[test]
fn undo_plans_again() {
    let open = [due(1, 16, 0)];
    let rows = plan(&[], &open, &[], at(15, 0), &Madrid);
    let ticked = plan(&rows, &[], &[], at(15, 45), &Madrid);
    assert!(ticked.is_empty(), "its open moments go with it");
    let back = plan(&ticked, &open, &[], at(15, 52), &Madrid);
    assert_eq!(
        states(&back),
        [(at(15, 50), State::LetGo), (at(16, 0), State::Open)]
    );

    let later = plan(&rows, &[due(1, 18, 0)], &[], at(15, 45), &Madrid);
    assert_eq!(next(&later)[0].at, at(17, 50));
    let back = plan(&later, &open, &[], at(15, 52), &Madrid);
    let open: Vec<_> = next(&back).iter().map(|r| r.at).collect();
    assert_eq!(open, [at(16, 0)]);
}

/// AC-5 (R-16): a meeting moved or cancelled takes its old moments away, and the moved one alerts
/// at its new time, also when the old one was answered. Two meetings at one time are two moments;
/// one meeting in two accounts is one.
#[test]
fn a_meeting_that_moves() {
    let rows = plan(&[], &[], &[meeting("a", at(10, 0))], at(9, 0), &Madrid);
    let moved = [meeting("a", at(11, 0))];
    let after = plan(&rows, &[], &moved, at(9, 1), &Madrid);
    assert_eq!(states(&after), [(at(10, 58), State::Open)]);
    let key = next(&rows)[0].key.clone();
    let answered = close(&rows, &key, State::Answered, at(9, 58));
    let after = plan(&answered, &[], &moved, at(9, 59), &Madrid);
    assert_eq!(
        next(&after).iter().map(|r| r.at).collect::<Vec<_>>(),
        [at(10, 58)]
    );
    assert!(plan(&rows, &[], &[], at(9, 1), &Madrid).is_empty());

    let mut copy = meeting("a", at(10, 0));
    copy.account = "google:personal".into();
    let three = [meeting("a", at(10, 0)), copy, meeting("b", at(10, 0))];
    assert_eq!(wanted(&[], &three, &[], &Madrid).len(), 2);
}

/// `meeting`, for which Google Calendar pops up these minutes before.
fn popping(id: &str, start: UtcDateTime, popups: &[u32]) -> Meeting {
    Meeting {
        popups: popups.to_vec(),
        ..meeting(id, start)
    }
}

/// AC-27 (R-50, R-51, R-53): a meeting speaks at each pop-up, until the moment to join, and 2 minutes
/// before whatever Google says; one of 5 minutes or less says nothing of its own. Every pop-up of
/// every event is its own moment.
#[test]
fn meeting_moments() {
    let start = at(10, 0);
    let join = (at(9, 58), start + SignedDuration::minutes(30));
    let cases: [(&[u32], &[UtcDateTime]); 6] = [
        (&[30], &[at(9, 30)]),
        (&[10, 60], &[at(9, 0), at(9, 50)]),
        (&[6], &[at(9, 54)]),
        (&[5], &[]),
        (&[0, 2], &[]),
        (&[], &[]),
    ];
    for (popups, calendar) in cases {
        let rows = plan(&[], &[], &[popping("a", start, popups)], at(8, 0), &Madrid);
        let mut expected: Vec<_> = calendar.iter().map(|at| (*at, join.0)).collect();
        expected.push(join);
        let got: Vec<_> = rows.iter().map(|r| (r.at, r.until.unwrap())).collect();
        assert_eq!(got, expected, "{popups:?}");
        assert!(rows.iter().all(|r| r.state == State::Open));
    }

    let two = [popping("a", start, &[10, 30]), popping("b", start, &[30])];
    let keys: HashSet<_> = wanted(&[], &two, &[], &Madrid)
        .into_iter()
        .map(|m| m.key)
        .collect();
    assert_eq!(keys.len(), 5);
    let ms = start.unix_timestamp() * 1000;
    assert!(keys.contains(&format!("meeting:{ms}:calendar:30:google:work:b")));
}

/// AC-27 (R-14, R-16): a pop-up already past when its event is first read is let go; one changed in
/// Google takes the old moment away; a moved event has new ones, though the old was answered; an
/// answer that says nothing leaves the join alone; and doing it twice changes nothing.
#[test]
fn calendar_moments_follow_the_calendar() {
    let start = at(10, 0);
    let late = plan(
        &[],
        &[],
        &[popping("a", start, &[30, 10])],
        at(9, 40),
        &Madrid,
    );
    assert_eq!(
        states(&late),
        [
            (at(9, 30), State::LetGo),
            (at(9, 50), State::Open),
            (at(9, 58), State::Open)
        ]
    );
    let open = |rows: &[Row]| next(rows).iter().map(|r| r.at).collect::<Vec<_>>();

    let rows = plan(&[], &[], &[popping("a", start, &[30])], at(9, 0), &Madrid);
    let again = plan(&rows, &[], &[popping("a", start, &[30])], at(9, 0), &Madrid);
    assert_eq!(again, rows);
    let changed = [popping("a", start, &[15])];
    assert_eq!(
        open(&plan(&rows, &[], &changed, at(9, 1), &Madrid)),
        [at(9, 45), at(9, 58)]
    );
    let silent = [meeting("a", start)];
    assert_eq!(
        open(&plan(&rows, &[], &silent, at(9, 1), &Madrid)),
        [at(9, 58)]
    );
    let answered = close(&rows, &rows[0].key, State::Answered, at(9, 31));
    let moved = [popping("a", at(11, 0), &[30])];
    assert_eq!(
        open(&plan(&answered, &[], &moved, at(9, 32), &Madrid)),
        [at(10, 30), at(10, 58)]
    );
}

/// AC-27 (R-50): one meeting in two accounts speaks at the pop-ups of both, once each.
#[test]
fn two_accounts_add_their_popups() {
    let mut copy = popping("a", at(10, 0), &[60, 30]);
    copy.account = "google:personal".into();
    let own = popping("a", at(10, 0), &[30, 20]);
    for both in [[own.clone(), copy.clone()], [copy, own]] {
        let rows = plan(&[], &[], &both, at(8, 0), &Madrid);
        let ats: Vec<_> = rows.iter().map(|r| r.at).collect();
        assert_eq!(ats, [at(9, 0), at(9, 30), at(9, 40), at(9, 58)]);
        for now in [at(9, 0), at(9, 40)] {
            assert_eq!(meeting_ids(&alert(&rows, &[], &both, now)), ["a"], "{now}");
        }
    }
}

/// AC-28 (R-52): what does not alert, in the words of Google's calendar tool and of its API; an
/// invitation not answered, or answered with maybe, does.
#[test]
fn events_that_do_not_alert() {
    let event = |id: &str, kind: Option<&str>, response: Option<&str>| Event {
        account: "google:work".into(),
        id: id.into(),
        calendar: None,
        title: id.into(),
        start: at(10, 0),
        end: at(10, 30),
        all_day: false,
        url: None,
        status: None,
        organizer: None,
        attendees: Vec::new(),
        popups: Some(vec![30]),
        response: response.map(str::to_owned),
        kind: kind.map(str::to_owned),
    };
    let mut all_day = event("all day", None, None);
    all_day.all_day = true;
    let mut cancelled = event("cancelled", None, None);
    cancelled.status = Some("cancelled".into());
    let mut events = vec![
        all_day,
        cancelled,
        event("declined", Some("DEFAULT"), Some("declined")),
        event("own", None, None),
        event("plain", Some("DEFAULT"), Some("accepted")),
        event("from mail", Some("FROM_GMAIL"), None),
        event("not answered", Some("default"), Some("needsAction")),
        event("maybe", None, Some("tentative")),
    ];
    for kind in [
        "FOCUS_TIME",
        "focusTime",
        "OUT_OF_OFFICE",
        "outOfOffice",
        "WORKING_LOCATION",
        "workingLocation",
        "BIRTHDAY",
        "birthday",
    ] {
        events.push(event(kind, Some(kind), None));
    }
    let meetings = meetings_ahead(events, at(9, 0));
    let ids: Vec<_> = meetings.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, ["own", "plain", "from mail", "not answered", "maybe"]);
    assert!(meetings.iter().all(|m| m.popups == [30]));
}

/// Section 5: what is planned from the calendar is every cached meeting still to end, whatever
/// its day; all-day and cancelled events are not meetings.
#[test]
fn every_meeting_still_to_end_is_planned() {
    let event = |id: &str, start: UtcDateTime| Event {
        account: "google:work".into(),
        id: id.into(),
        calendar: None,
        title: id.into(),
        start,
        end: start + SignedDuration::minutes(30),
        all_day: false,
        url: None,
        status: None,
        organizer: None,
        attendees: Vec::new(),
        popups: None,
        response: None,
        kind: None,
    };
    let mut holiday = event("holiday", at(9, 0));
    holiday.all_day = true;
    let mut cancelled = event("cancelled", at(17, 0));
    cancelled.status = Some("cancelled".into());
    let events = vec![
        event("ended", at(8, 0)),
        event("running", at(8, 50)),
        holiday,
        cancelled,
        event("after midnight", at(23, 59) + SignedDuration::minutes(16)),
    ];
    let got: Vec<_> = meetings_ahead(events, at(9, 0))
        .into_iter()
        .map(|m| m.id)
        .collect();
    assert_eq!(got, ["running", "after midnight"]);
}

/// R-15: its first alert slept through and the one at its time answered, a to-do says nothing more
/// when the Mac then flies west and ten minutes before is still to come there; nor let go.
#[test]
fn flying_west_does_not_bring_back_the_first_alert() {
    let tasks = [due(7, 16, 0)];
    for state in [State::Answered, State::LetGo] {
        let rows = plan(&[], &tasks, &[], at(9, 0), &Madrid);
        let rows = plan(&rows, &tasks, &[], at(16, 5), &Madrid);
        assert_eq!(states(&rows), [(at(16, 0), State::Open)]);
        let rows = close(&rows, "task:7:on-time:2026-11-27T16:00", state, at(16, 6));
        let rows = plan(&rows, &tasks, &[], at(16, 10), &Fixed(0));
        assert!(next(&rows).is_empty(), "{state:?}: {rows:?}");
    }
}

/// "Costly failure" (review of PR 1326): ticked and undone with its card up, its row is let go; the
/// answer on that card still counts, and one let go afterwards does not undo it.
#[test]
fn an_answer_counts_over_let_go() {
    let tasks = [due(7, 16, 0)];
    let ahead = "task:7:ahead:2026-11-27T16:00";
    let rows = plan(&[], &tasks, &[], at(15, 52), &Madrid);
    assert_eq!(states(&rows)[0], (at(15, 50), State::LetGo));
    let rows = close(&rows, ahead, State::Answered, at(15, 53));
    let rows = close(&rows, ahead, State::LetGo, at(15, 54));
    let rows = plan(&rows, &tasks, &[], at(15, 54), &Madrid);
    assert!(next(&rows).is_empty(), "{rows:?}");
}

/// The moments carry nothing of the to-do but its id and time as given: no title is written down,
/// and one answered for 16:00 says nothing about 16:05.
#[test]
fn a_key_is_the_time_as_given() {
    let keys = |zone: &dyn Zone| -> Vec<String> {
        wanted(&[due(7, 16, 5)], &[], &[], zone)
            .into_iter()
            .map(|m: Moment| m.key)
            .collect()
    };
    assert_eq!(
        keys(&Madrid),
        [
            "task:7:ahead:2026-11-27T16:05",
            "task:7:on-time:2026-11-27T16:05"
        ]
    );
    assert_eq!(keys(&Madrid), keys(&Fixed(-5)));
}

// --- Remind me later (slice 3) ---------------------------------------------------------------

/// `task` once `change` is written.
fn with(task: &Task, change: TaskUpdate) -> Task {
    Task {
        day: change.day.unwrap_or(task.day),
        due: change.due.unwrap_or(task.due),
        remind: change.remind.unwrap_or(task.remind),
        rolled: change.rolled.unwrap_or(task.rolled),
        ..task.clone()
    }
}

/// `task` put off at `now`, as Remind me later does.
fn put_off(task: &Task, reminder: Reminder, now: UtcDateTime) -> Task {
    let change = task.put_off(reminder, now, &Madrid, &DayRules::default());
    with(task, change.expect("still ahead"))
}

/// The moments that alert from now on, by their kind and time.
fn to_come(rows: &[Row]) -> Vec<(String, UtcDateTime)> {
    let kind = |r: &Row| r.key.split(':').nth(2).unwrap().to_owned();
    next(rows).iter().map(|r| (kind(r), r.at)).collect()
}

/// AC-17 (R-4, R-5): put off past its due time, only the reminder speaks. Put off to between the
/// alert ahead and the due time, the due time still does; and with neither, only the reminder.
#[test]
fn put_off_silences_the_due_time() {
    let task = due(1, 16, 0);
    let now = at(15, 51);
    let rows = plan(&[], std::slice::from_ref(&task), &[], at(9, 0), &Madrid);
    let later = |length| {
        let task = put_off(&task, Reminder::after(now, length), now);
        to_come(&plan(&rows, &[task], &[], now, &Madrid))
    };
    assert_eq!(
        later(SignedDuration::HOUR),
        [("reminder".into(), at(16, 51))]
    );
    assert_eq!(
        later(SignedDuration::minutes(4)),
        [
            ("reminder".into(), at(15, 55)),
            ("on-time".into(), at(16, 0))
        ]
    );
    let undated = Task {
        due: None,
        ..task.clone()
    };
    let off = put_off(&undated, Reminder::after(now, SignedDuration::HOUR), now);
    assert_eq!(
        to_come(&plan(&[], &[off], &[], now, &Madrid)),
        [("reminder".into(), at(16, 51))]
    );
}

/// AC-17 (R-2): a reminder answered inside the ten minutes before the due time says it all; one
/// answered earlier does not.
#[test]
fn a_reminder_answered_near_the_due_time_silences_it() {
    let now = at(15, 0);
    for (remind_at, answered, left) in [
        (at(15, 55), at(15, 56), vec![]),
        (
            at(15, 40),
            at(15, 41),
            vec![("ahead".into(), at(15, 50)), ("on-time".into(), at(16, 0))],
        ),
    ] {
        let task = put_off(&due(1, 16, 0), Reminder::after(now, remind_at - now), now);
        let tasks = [task];
        let rows = plan(&[], &tasks, &[], now, &Madrid);
        let reminder = rows.iter().find(|r| r.at == remind_at).unwrap().key.clone();
        let rows = plan(&rows, &tasks, &[], answered, &Madrid);
        let rows = close(&rows, &reminder, State::Answered, answered);
        let rows = plan(&rows, &tasks, &[], answered, &Madrid);
        assert_eq!(to_come(&rows), left, "answered at {answered}");
    }
}

/// AC-17 (R-2, #1405): only an answer silences the due time, never a reminder that had its time on
/// screen; and only its own to-do's, not that of one whose number starts the same.
#[test]
fn a_reminder_let_go_or_of_another_to_do_leaves_the_due_time() {
    let now = at(15, 0);
    let ours = put_off(&due(1, 16, 0), Reminder::after(now, at(15, 55) - now), now);
    let tasks = [ours, due(12, 16, 0)];
    let rows = plan(&[], &tasks, &[], at(15, 56), &Madrid);
    let reminder = rows.iter().find(|r| r.at == at(15, 55)).unwrap();
    let speak = |state| {
        close(&rows, &reminder.key, state, at(15, 56))
            .iter()
            .filter(|r| r.at == at(16, 0) && r.state == State::Open)
            .count()
    };
    assert_eq!(speak(State::LetGo), 2);
    assert_eq!(speak(State::Answered), 1);
}

/// AC-16, AC-17 (R-14, R-16): put off at 15:51 and brought back a minute later, by ⌘Z or Bring
/// back now, it is silent then and alerts at 16:00.
#[test]
fn brought_back_alerts_again() {
    let task = due(1, 16, 0);
    let rows = plan(&[], std::slice::from_ref(&task), &[], at(9, 0), &Madrid);
    let off = put_off(
        &task,
        Reminder::after(at(15, 51), SignedDuration::HOUR),
        at(15, 51),
    );
    let rows = plan(&rows, std::slice::from_ref(&off), &[], at(15, 51), &Madrid);
    let back = with(
        &off,
        off.bring_back(at(15, 52), &Madrid, &DayRules::default()),
    );
    for task in [task, back] {
        let rows = plan(&rows, &[task], &[], at(15, 52), &Madrid);
        assert_eq!(to_come(&rows), [("on-time".into(), at(16, 0))]);
    }
}

/// AC-17 (R-23): the due time never moves. One the user gives clears the reminder only when it
/// falls before it, a day without an hour counting to its end; a day clears it, ahead or past.
#[test]
fn a_later_due_time_keeps_the_reminder() {
    let monday = Reminder::on(date(Month::November, 30), time!(9:00), &Madrid);
    let task = put_off(&due(1, 16, 0), monday, at(9, 0));
    assert_eq!(task.due, due(1, 16, 0).due);
    let given = |change: TaskUpdate| {
        with(
            &task,
            change.given_for(&task, &Madrid, &DayRules::default()),
        )
        .remind
    };
    let due_on = |month, day, hour: Option<u8>| TaskUpdate {
        due: Some(Some(Due {
            date: date(month, day),
            time: hour.map(|h| Time::from_hms(h, 0, 0).unwrap()),
        })),
        ..TaskUpdate::default()
    };
    assert_eq!(given(due_on(Month::November, 27, Some(17))), None);
    assert_eq!(given(due_on(Month::November, 29, None)), None);
    assert_eq!(given(due_on(Month::November, 30, Some(8))), None);
    assert_eq!(given(due_on(Month::November, 30, None)), Some(monday));
    assert_eq!(given(due_on(Month::December, 4, Some(17))), Some(monday));
    let cleared = TaskUpdate {
        due: Some(None),
        ..TaskUpdate::default()
    };
    assert_eq!(given(cleared), Some(monday));
    let friday = TaskUpdate {
        day: Some(Some(date(Month::December, 4))),
        ..TaskUpdate::default()
    };
    assert_eq!(given(friday), None);
}

/// AC-17 (R-21 to R-23): put off, a to-do with a day takes the reminder's and starts its
/// roll-overs again; one without keeps none. After midnight the day is still the one before. A
/// time already past is refused. What undoes it is written with it.
#[test]
fn a_put_off_todo_takes_the_day_of_its_reminder() {
    let now = at(22, 0);
    let rolled = Task {
        day: Some(date(Month::November, 25)),
        rolled: 2,
        ..due(1, 16, 0)
    };
    let tonight = Reminder::after(now, SignedDuration::hours(3));
    let off = put_off(&rolled, tonight, now);
    assert_eq!(
        (off.day, off.rolled),
        (Some(date(Month::November, 27)), 0),
        "01:00 is still Friday"
    );
    let monday = Reminder::on(date(Month::November, 30), time!(9:00), &Madrid);
    assert_eq!(monday.instant(), utc(Month::November, 30, 8, 0), "9:00");
    assert_eq!(
        put_off(&rolled, monday, now).day,
        Some(date(Month::November, 30))
    );
    assert_eq!(put_off(&due(1, 16, 0), monday, now).day, None);

    let past = Reminder::on(date(Month::November, 27), time!(9:00), &Madrid);
    assert!(
        rolled
            .put_off(past, now, &Madrid, &DayRules::default())
            .is_none()
    );
    let change = rolled
        .put_off(monday, now, &Madrid, &DayRules::default())
        .unwrap();
    assert_eq!(with(&off, rolled.before(&change)), rolled);
    let back = off.bring_back(now, &Madrid, &DayRules::default());
    assert!(!with(&off, back).remind.unwrap().is_ahead(ms(now)));
}

fn ms(at: UtcDateTime) -> i64 {
    (at.unix_timestamp_nanos() / 1_000_000) as i64
}

/// AC-19 (R-15): when the zone moves, "in 1 hour" keeps its instant and "Monday 9:00" its hour. A
/// reminder already past stays past: flying west does not put its to-do off twice.
#[test]
fn a_length_and_an_hour_across_zones() {
    let now = at(12, 0);
    let monday = Reminder::on(date(Month::November, 30), time!(9:00), &Madrid);
    let mut tasks = [
        put_off(
            &due(1, 9, 0),
            Reminder::after(now, SignedDuration::HOUR),
            now,
        ),
        put_off(&due(2, 9, 0), monday, now),
        put_off(
            &due(3, 9, 0),
            Reminder::on(date(Month::November, 27), time!(9:00), &Madrid),
            at(8, 0),
        ),
    ];
    let rows = plan(&[], &tasks, &[], now, &Madrid);
    let keys = |rows: &[Row]| -> Vec<String> { rows.iter().map(|r| r.key.clone()).collect() };

    let new_york = Fixed(-5);
    follow_zone(&mut tasks, now, &new_york);
    let flown = plan(&rows, &tasks, &[], now, &new_york);
    assert_eq!(
        to_come(&flown)
            .into_iter()
            .filter(|(kind, _)| kind == "reminder")
            .collect::<Vec<_>>(),
        [
            ("reminder".into(), at(13, 0)),
            ("reminder".into(), utc(Month::November, 30, 14, 0)),
        ]
    );
    assert_eq!(tasks[2].remind.unwrap().instant(), at(9, 0));
    let mut before = keys(&rows);
    let mut after = keys(&flown);
    before.sort();
    after.retain(|k| before.contains(k));
    after.sort();
    assert_eq!(after, before, "the same moments");
}

// --- What an alert shows (slice 2) -----------------------------------------------------------

/// The alert at `now`, with nothing on screen and nothing in its way.
fn alert<'a>(
    rows: &[Row],
    tasks: &'a [Task],
    meetings: &'a [Meeting],
    now: UtcDateTime,
) -> Option<View<'a>> {
    view(rows, tasks, meetings, &[], May::Everything, now)
}

fn todo_ids(view: &Option<View<'_>>) -> Vec<TaskId> {
    let view = view.as_ref();
    view.map_or_else(Vec::new, |v| v.todos.iter().map(|t| t.id).collect())
}

fn meeting_ids<'a>(view: &Option<View<'a>>) -> Vec<&'a str> {
    let view = view.as_ref();
    view.map_or_else(Vec::new, |v| {
        v.meetings.iter().map(|m| m.id.as_str()).collect()
    })
}

/// What ↵ joins, `None` for Open Today.
fn enter_joins<'a>(view: &Option<View<'a>>) -> Option<&'a str> {
    match view.as_ref()?.enter {
        Enter::Join(meeting) => Some(&meeting.id),
        Enter::OpenToday => None,
    }
}

fn with_link(id: &str, start: UtcDateTime) -> Meeting {
    Meeting {
        url: Some(format!("https://meet.example.com/{id}")),
        ..meeting(id, start)
    }
}

fn secs(s: u64) -> Duration {
    Duration::from_secs(s)
}

/// AC-6 (R-6, R-11): what passed while away is one alert, the one that waited longest first, each
/// named once; a meeting that has ended is not named, nor is a to-do still to come.
#[test]
fn what_waits_is_one_alert() {
    let tasks = [due(1, 12, 0), due(2, 11, 0), due(3, 11, 30), due(4, 18, 0)];
    let meetings = [
        meeting("ended", at(10, 0)),
        meeting("running", at(11, 50)),
        meeting("later", at(17, 0)),
    ];
    let rows = plan(&[], &tasks, &meetings, at(9, 0), &Madrid);
    let shown = alert(&rows, &tasks, &meetings, at(12, 5));
    assert_eq!(todo_ids(&shown), [2, 3, 1]);
    assert_eq!(meeting_ids(&shown), ["running"]);
    assert_eq!(shown.unwrap().keys.len(), 4);
    assert_eq!(alert(&rows, &tasks, &meetings, at(9, 5)), None);
}

/// AC-8 (R-6): from ten minutes before to its time a to-do's alert goes on, naming it once.
#[test]
fn a_todo_is_named_once_across_its_time() {
    let tasks = [due(7, 16, 0)];
    let rows = plan(&[], &tasks, &[], at(9, 0), &Madrid);
    let keys = |now| alert(&rows, &tasks, &[], now).unwrap().keys;
    assert_eq!(keys(at(15, 59)), ["task:7:ahead:2026-11-27T16:00"]);
    assert_eq!(keys(at(16, 0)), ["task:7:on-time:2026-11-27T16:00"]);
}

/// AC-6, AC-8 (R-7, R-8, R-10): ↵ joins the meeting that starts last, and it is named first. Two at
/// the same start, or one with no web link, and ↵ opens Today.
#[test]
fn which_join() {
    let running = with_link("running", at(11, 30));
    let next_one = with_link("next", at(11, 51));
    let same_start = with_link("same", at(11, 51));
    let no_link = meeting("bare", at(11, 51));
    let odd_link = Meeting {
        url: Some("file:///etc/hosts".into()),
        ..meeting("odd", at(11, 51))
    };
    let tasks = [due(1, 12, 0)];
    let cases: [(&[Meeting], &[&str], Option<&str>); 6] = [
        (
            std::slice::from_ref(&running),
            &["running"],
            Some("running"),
        ),
        (
            &[running.clone(), next_one.clone()],
            &["next", "running"],
            Some("next"),
        ),
        (
            &[running.clone(), next_one, same_start],
            &["next", "running", "same"],
            None,
        ),
        (&[running.clone(), no_link], &["bare", "running"], None),
        (&[odd_link], &["odd"], None),
        (&[], &[], None),
    ];
    for (meetings, order, joins) in cases {
        let rows = plan(&[], &tasks, meetings, at(9, 0), &Madrid);
        let shown = alert(&rows, &tasks, meetings, at(11, 50));
        assert_eq!(meeting_ids(&shown), order);
        assert_eq!(enter_joins(&shown), joins, "{order:?}");
        assert_eq!(todo_ids(&shown), [1], "a to-do never takes ↵ from a Join");
    }
}

/// AC-8 (R-10): with nothing to join, the next meeting to start comes first, not the one that starts at this
/// very moment nor the last one; the rest by their start.
#[test]
fn the_next_to_start_comes_first() {
    let meetings = [
        meeting("now", at(11, 50)),
        meeting("next", at(11, 51)),
        meeting("last", at(11, 52)),
    ];
    let rows = plan(&[], &[], &meetings, at(9, 0), &Madrid);
    let shown = alert(&rows, &[], &meetings, at(11, 50));
    assert_eq!(meeting_ids(&shown), ["next", "now", "last"]);
}

/// R-10 (review of PR 1341): what is named first does not change by itself as a time comes.
#[test]
fn the_names_keep_their_order() {
    let tasks = [due(1, 12, 0), due(2, 12, 5)];
    let meetings = [with_link("a", at(11, 58)), with_link("b", at(11, 58))];
    let rows = plan(&[], &tasks, &meetings, at(9, 0), &Madrid);
    for now in [at(11, 57), at(11, 58), at(12, 1)] {
        let shown = alert(&rows, &tasks, &meetings, now);
        assert_eq!(meeting_ids(&shown), ["a", "b"], "{now}");
        assert_eq!(todo_ids(&shown), [1, 2], "{now}");
    }
}

/// AC-16 (R-6, R-10): a reminder is in the alert, in the order the to-dos' times came, and keeps its
/// place when its due time comes too.
#[test]
fn a_reminder_is_shown_in_its_place() {
    let now = at(11, 0);
    let undated = Task {
        due: None,
        ..due(1, 0, 0)
    };
    let tasks = [
        put_off(
            &undated,
            Reminder::after(now, SignedDuration::minutes(62)),
            now,
        ),
        due(2, 12, 0),
        put_off(
            &due(3, 12, 5),
            Reminder::after(now, SignedDuration::minutes(61)),
            now,
        ),
    ];
    let rows = plan(&[], &tasks, &[], now, &Madrid);
    for now in [at(12, 3), at(12, 5)] {
        let shown = alert(&rows, &tasks, &[], now);
        assert_eq!(todo_ids(&shown), [2, 3, 1], "{now}");
    }
}

/// AC-8, AC-27 (R-6, R-8): at a calendar reminder ↵ opens Today, though the meeting has a link; one
/// at its join moment beside it has Join and is named first. Two reminders of one meeting that wait
/// name it once, and all go at the moment to join.
#[test]
fn a_calendar_reminder_does_not_join() {
    let linked = |id: &str, start, popups: &[u32]| Meeting {
        popups: popups.to_vec(),
        ..with_link(id, start)
    };
    let meetings = [
        linked("soon", at(10, 2), &[]),
        linked("later", at(10, 30), &[30, 20]),
    ];
    let rows = plan(&[], &[], &meetings, at(9, 0), &Madrid);
    let both = alert(&rows, &[], &meetings, at(10, 0));
    assert_eq!(meeting_ids(&both), ["soon", "later"]);
    assert_eq!(enter_joins(&both), Some("soon"));

    let later = &meetings[1..];
    let rows = plan(&[], &[], later, at(9, 0), &Madrid);
    let waiting = alert(&rows, &[], later, at(10, 12));
    assert_eq!(meeting_ids(&waiting), ["later"]);
    assert_eq!(enter_joins(&waiting), None);
    assert_eq!(waiting.unwrap().keys.len(), 2);
    let joining = alert(&rows, &[], later, at(10, 28));
    assert_eq!(enter_joins(&joining), Some("later"));
    assert_eq!(joining.unwrap().keys, [join_key(&later[0])]);
}

/// R-6: past a Draft only a join may speak; the morning card gives way to a calendar reminder too.
/// During a dictation the meeting that was up stays when its time to join comes.
#[test]
fn a_calendar_reminder_waits_for_a_draft() {
    let meetings = [popping("a", at(10, 0), &[30])];
    let rows = plan(&[], &[], &meetings, at(9, 0), &Madrid);
    let shown = |up: &[String], may, now| {
        let v = view(&rows, &[], &meetings, up, may, now);
        meeting_ids(&v).len()
    };
    assert_eq!(shown(&[], May::Joins, at(9, 31)), 0);
    assert_eq!(shown(&[], May::Joins, at(9, 58)), 1);
    assert_eq!(shown(&[], May::Meetings, at(9, 31)), 1);
    let up = alert(&rows, &[], &meetings, at(9, 57)).unwrap().keys;
    assert_eq!(shown(&up, May::WhatIsUp, at(9, 58)), 1);
    assert_eq!(shown(&[], May::WhatIsUp, at(9, 58)), 0);
}

/// AC-6 (R-7): Join answers only its meeting; the other and the to-do stay up. Then Esc ends it.
#[test]
fn a_press_answers_what_it_is_about() {
    let tasks = [due(1, 12, 0)];
    let meetings = [
        with_link("running", at(11, 30)),
        with_link("next", at(11, 51)),
    ];
    let mut rows = plan(&[], &tasks, &meetings, at(9, 0), &Madrid);
    let now = at(11, 50);
    let Enter::Join(joined) = alert(&rows, &tasks, &meetings, now).unwrap().enter else {
        panic!("no Join");
    };
    rows = close(&rows, &join_key(joined), State::Answered, now);
    let rest = alert(&rows, &tasks, &meetings, now);
    assert_eq!(meeting_ids(&rest), ["running"]);
    assert_eq!(todo_ids(&rest), [1]);
    for key in rest.unwrap().keys {
        rows = close(&rows, &key, State::Answered, now);
    }
    assert_eq!(alert(&rows, &tasks, &meetings, now), None);
}

/// AC-21 (R-20): Later offers a to-do's own time only while it is the one to-do shown, and by its
/// alert ahead alone; a meeting beside it changes nothing. Let go, the alert ahead leaves the one at
/// its time.
#[test]
fn its_own_time_is_offered_on_the_alert_ahead() {
    let tasks = [due(1, 12, 0), due(2, 12, 1)];
    let meetings = [meeting("m", at(11, 52))];
    let rows = plan(&[], &tasks, &meetings, at(9, 0), &Madrid);
    let offered = |now| {
        let view = alert(&rows, &tasks, &meetings, now).unwrap();
        only_ahead(&view).map(|t| t.id)
    };
    assert_eq!(offered(at(11, 50)), Some(1));
    assert_eq!(offered(at(11, 51)), None, "two to-dos");
    let one = plan(&[], &tasks[..1], &[], at(9, 0), &Madrid);
    let view = alert(&one, &tasks, &[], at(12, 0)).unwrap();
    assert_eq!(only_ahead(&view), None, "its time has come");

    let ahead = alert(&one, &tasks, &[], at(11, 50)).unwrap().keys;
    let closed = close(&one, &ahead[0], State::LetGo, at(11, 50));
    let closed = plan(&closed, &tasks[..1], &[], at(11, 51), &Madrid);
    assert_eq!(alert(&closed, &tasks, &[], at(11, 59)), None);
    assert!(alert(&closed, &tasks, &[], at(12, 0)).is_some());
}

/// AC-6 (R-15): an hour passed by flying east waits at once; one answered does not wait again after
/// flying back west.
#[test]
fn a_zone_change_neither_loses_nor_repeats() {
    let tasks = [due(7, 16, 0)];
    let rows = plan(&[], &tasks, &[], at(9, 0), &Madrid);
    let now = at(14, 30);
    assert_eq!(alert(&rows, &tasks, &[], now), None);
    // Two hours east it is 16:30.
    let rows = plan(&rows, &tasks, &[], now, &Fixed(3));
    let shown = alert(&rows, &tasks, &[], now).expect("16:00 has passed there");
    let rows = close(&rows, &shown.keys[0], State::Answered, now);
    for later in [at(15, 50), at(16, 0), at(18, 0)] {
        let rows = plan(&rows, &tasks, &[], later, &Madrid);
        assert_eq!(alert(&rows, &tasks, &[], later), None, "{later}");
    }
}

/// R-6, R-12, AC-11: who may speak, whatever else is on screen.
#[test]
fn who_may_speak() {
    let free = Conditions::default();
    let on = |place| Conditions { place, ..free };
    let card = |s| on(Place::Card { untouched: secs(s) });
    let draft = |s, editing| {
        on(Place::Draft {
            untouched: secs(s),
            editing,
        })
    };
    let old_card = card(300);
    let in_call = |now| Conditions {
        call: Call::On(secs(60)),
        ..now
    };
    for (now, may) in [
        (free, May::Everything),
        (Conditions { away: true, ..free }, May::Nothing),
        (
            Conditions {
                paused: true,
                ..free
            },
            May::Nothing,
        ),
        (
            Conditions {
                panel_open: true,
                ..free
            },
            May::Nothing,
        ),
        (
            Conditions {
                working: true,
                ..free
            },
            May::Nothing,
        ),
        (Conditions { busy: true, ..free }, May::WhatIsUp),
        (
            Conditions {
                choosing: true,
                ..free
            },
            May::WhatIsUp,
        ),
        // Two minutes left alone pass a card, but nothing else that holds.
        (card(119), May::Nothing),
        (card(120), May::Everything),
        (
            Conditions {
                away: true,
                ..old_card
            },
            May::Nothing,
        ),
        (
            Conditions {
                panel_open: true,
                ..old_card
            },
            May::Nothing,
        ),
        (
            Conditions {
                working: true,
                ..old_card
            },
            May::Nothing,
        ),
        (
            Conditions {
                busy: true,
                ..old_card
            },
            May::WhatIsUp,
        ),
        // A Draft gives way to a meeting's join only.
        (draft(119, false), May::Nothing),
        (draft(120, false), May::Joins),
        (draft(300, true), May::Nothing),
        // Parked, it holds the to-dos under the alert that passed it too, and never opens the way
        // over what the user just asked for.
        (
            Conditions {
                draft_parked: true,
                ..free
            },
            May::Joins,
        ),
        (
            Conditions {
                draft_parked: true,
                ..card(10)
            },
            May::Nothing,
        ),
        (
            Conditions {
                draft_parked: true,
                ..old_card
            },
            May::Joins,
        ),
        // The morning card is the to-dos' alert.
        (
            Conditions {
                morning_due: true,
                ..free
            },
            May::Meetings,
        ),
        (on(Place::Morning), May::Meetings),
        (
            Conditions {
                morning_due: true,
                ..card(10)
            },
            May::Nothing,
        ),
        (
            Conditions {
                morning_due: true,
                ..old_card
            },
            May::Meetings,
        ),
        // A call holds the to-dos, opens no other way, and leaves up what a dictation does (R-60).
        (in_call(free), May::Meetings),
        (in_call(card(10)), May::Nothing),
        (in_call(old_card), May::Meetings),
        (in_call(draft(120, false)), May::Joins),
        (in_call(Conditions { busy: true, ..free }), May::WhatIsUp),
        (
            Conditions {
                call: Call::Soon(secs(1)),
                ..free
            },
            May::Everything,
        ),
    ] {
        assert_eq!(may_say(&now), may, "{now:?}");
    }
}

/// Spec 1293 R-11 (AC-32): a meeting HyperMe records is a call at once, with no app on the
/// microphone and while nothing can be read. It starts with the app that was there first, and the
/// two are one call, whichever ends before the other.
#[test]
fn a_meeting_that_is_recorded_is_a_call() {
    let talk = ProcessUse {
        pid: 4,
        bundle_id: Some("com.example.Talk".into()),
        ours: false,
        microphone: true,
        sound: true,
    };
    let mut senses = Senses::new(secs(0));
    let mut reading = |at: u64, processes: Option<&[ProcessUse]>| {
        senses.read(secs(at), Cause::ListChanged, processes);
        senses.reading().clone()
    };
    let on = |s| Call::On(secs(s));
    let uses = std::slice::from_ref(&talk);

    // In a room.
    let mut calls = Calls::default();
    calls.hear(&reading(1, Some(&[])), secs(1));
    assert!(calls.record(Some(secs(100)), secs(100)));
    assert!(!calls.record(Some(secs(100)), secs(101)));
    assert_eq!(calls.at(secs(100)), on(0));
    calls.hear(&reading(200, None), secs(200));
    assert_eq!(calls.at(secs(200)), on(100));
    assert!(calls.record(None, secs(300)));
    assert_eq!(calls.at(secs(300)), Call::No);

    // Said yes 10 seconds into a call that goes on after the recording.
    calls.hear(&reading(1000, Some(&[])), secs(1000));
    calls.hear(&reading(1010, Some(uses)), secs(1010));
    calls.record(Some(secs(1020)), secs(1020));
    assert_eq!(calls.at(secs(1020)), on(10));
    calls.record(None, secs(1100));
    assert_eq!(calls.at(secs(1100)), on(90));

    // The app lets go first, and the call is still the one from 1010.
    calls.record(Some(secs(1200)), secs(1200));
    calls.hear(&reading(1300, Some(&[])), secs(1300));
    assert_eq!(calls.at(secs(1300)), on(290));
    calls.record(None, secs(1330));
    assert_eq!(calls.at(secs(1330)), Call::No);

    // A meeting that ends with an app only just on the microphone: that is no call yet.
    calls.record(Some(secs(2000)), secs(2000));
    calls.hear(&reading(2090, Some(uses)), secs(2090));
    calls.record(None, secs(2100));
    assert_eq!(calls.at(secs(2100)), Call::Soon(secs(20)));

    // "No meeting", said again while nothing can be read, does not lose when the call started.
    calls.hear(&reading(2990, Some(&[])), secs(2990));
    calls.hear(&reading(3000, Some(uses)), secs(3000));
    calls.hear(&reading(3060, None), secs(3060));
    assert!(!calls.record(None, secs(3065)));
    calls.hear(&reading(3070, Some(uses)), secs(3070));
    assert_eq!(calls.at(secs(3100)), on(100));
}

/// AC-32 (R-60): one other app with the microphone for 30 seconds is a call, whatever app it is.
/// HyperMe itself, sound alone, two apps one after the other and what cannot be read are not. The
/// call starts when the first app did, also after a time when nothing could be read.
#[test]
fn what_is_a_call() {
    let process = |pid, id: &str, microphone, sound| ProcessUse {
        pid,
        bundle_id: Some(id.into()),
        ours: id == "org.hyperme.HyperMe",
        microphone,
        sound,
    };
    let hyper = process(1, "org.hyperme.HyperMe", true, true);
    let music = process(2, "com.example.Player", false, true);
    let notes = process(3, "com.example.Recorder", true, false);
    let talk = process(4, "com.example.Talk", true, true);
    let mut senses = Senses::new(secs(0));
    let mut calls = Calls::default();
    let mut hears = |at: u64, processes: Option<&[&ProcessUse]>| {
        let processes: Option<Vec<ProcessUse>> =
            processes.map(|all| all.iter().map(|p| (*p).clone()).collect());
        senses.read(secs(at), Cause::ListChanged, processes.as_deref());
        let news = calls.hear(senses.reading(), secs(at));
        (news, calls)
    };
    let on = |s| Call::On(secs(s));
    let soon = |s| Call::Soon(secs(s));

    let (news, calls) = hears(1, Some(&[&hyper, &music]));
    assert_eq!((news, calls.at(secs(900))), (false, Call::No));

    let (news, calls) = hears(1000, Some(&[&hyper, &music, &talk]));
    assert!(news);
    assert_eq!(calls.at(secs(1029)), soon(1));
    assert_eq!(calls.at(secs(1030)), on(30));
    // Every 2 seconds in a meeting, and when the music stops: nothing new.
    assert!(!hears(1002, Some(&[&hyper, &music, &talk])).0);
    assert!(!hears(1040, Some(&[&talk])).0);
    // Another app takes over in the middle, and the call goes on.
    assert!(!hears(1050, Some(&[&talk, &notes])).0);
    let (_, calls) = hears(1090, Some(&[&notes]));
    assert_eq!(calls.at(secs(1090)), on(90));
    // It lets go: the sensor still names it once.
    let (news, calls) = hears(1100, Some(&[]));
    assert_eq!((news, calls.at(secs(1100))), (true, Call::No));

    // 20 seconds of one and 20 of another are no call.
    hears(2000, Some(&[&talk]));
    let (_, calls) = hears(2020, Some(&[&notes]));
    assert_eq!(calls.at(secs(2040)), soon(10));

    // A call from 2020 that cannot be read for a while.
    let (news, calls) = hears(3000, None);
    assert_eq!((news, calls.at(secs(3000))), (true, Call::No));
    let (_, calls) = hears(3010, Some(&[&notes]));
    assert_eq!(calls.at(secs(3010)), soon(30));
    assert_eq!(calls.at(secs(3040)), on(1020));
    // Over while it could not be read: the next one starts afresh.
    hears(3100, None);
    hears(3110, Some(&[]));
    let (_, calls) = hears(3200, Some(&[&talk]));
    assert_eq!(calls.at(secs(3230)), on(30));
}

/// AC-11 (R-6, R-12): with to-dos held an alert names only the meeting; during a dictation the one
/// that is up stays as it is, and with none up nothing rises.
#[test]
fn an_alert_shows_only_what_it_may() {
    let tasks = [due(1, 12, 0), due(2, 12, 1)];
    let meetings = [meeting("m", at(11, 53))];
    let rows = plan(&[], &tasks, &meetings, at(9, 0), &Madrid);
    let shown = |up: &[String], may, now| {
        let v = view(&rows, &tasks, &meetings, up, may, now);
        (todo_ids(&v), meeting_ids(&v).len())
    };
    let up = alert(&rows, &tasks, &meetings, at(11, 50)).unwrap().keys;
    assert_eq!(shown(&up, May::Everything, at(11, 51)), (vec![1, 2], 1));
    assert_eq!(shown(&up, May::Meetings, at(11, 51)), (vec![], 1));
    assert_eq!(shown(&up, May::Nothing, at(11, 51)), (vec![], 0));
    assert_eq!(shown(&[], May::WhatIsUp, at(11, 51)), (vec![], 0));
    assert_eq!(shown(&up, May::WhatIsUp, at(11, 51)), (vec![1], 0));
    // Its time comes during the dictation: the to-do is still the one that was up.
    assert_eq!(shown(&up, May::WhatIsUp, at(12, 0)), (vec![1], 0));
}

/// AC-34 (R-70): 200 to-dos and nothing due is one timer, for the next that comes; with an alert up
/// it is for the next that joins or has nothing left to say.
#[test]
fn one_timer_for_the_next() {
    let tasks: Vec<Task> = (0..200)
        .map(|i| due(i, 14 + (i / 60) as u8, (i % 60) as u8))
        .collect();
    let rows = plan(&[], &tasks, &[], at(9, 0), &Madrid);
    assert_eq!(next_change(&rows, at(9, 0)), Some(at(13, 50)));
    assert_eq!(next_change(&rows, at(13, 50)), Some(at(13, 51)));

    let one = [due(7, 16, 0)];
    let rows = plan(&[], &one, &[], at(9, 0), &Madrid);
    assert_eq!(next_change(&rows, at(15, 50)), Some(at(16, 0)));
    assert_eq!(next_change(&rows, at(16, 0)), None, "it waits until shown");
    let done = close(&rows, &rows[1].key, State::Answered, at(16, 0));
    assert_eq!(next_change(&done, at(16, 1)), None);
}

/// AC-8 (R-9): each moment has its own 60 seconds, counted from when it joined.
#[test]
fn each_moment_has_its_own_minute() {
    let (budget, ana) = ("budget".to_owned(), "ana".to_owned());
    let start = Instant::now();
    let mut time = Airtime::default();
    time.run(std::slice::from_ref(&budget), start);
    assert_eq!(time.next_end(), Some(start + secs(60)));
    time.run(&[budget.clone(), ana.clone()], start + secs(30));
    assert!(time.used_up(start + secs(59)).is_empty());
    assert_eq!(time.used_up(start + secs(60)), [budget]);
    time.run(std::slice::from_ref(&ana), start + secs(60));
    assert_eq!(time.next_end(), Some(start + secs(90)));
    assert_eq!(time.used_up(start + secs(90)), [ana]);
}

/// AC-11, AC-7 (R-9, R-13): the time adds up over what cuts it short, and does not run meanwhile.
#[test]
fn time_on_screen_adds_up() {
    let key = ["task:7:on-time:2026-11-27T16:00".to_owned()];
    let start = Instant::now();
    let mut time = Airtime::default();
    time.run(&key, start);
    time.run(&[], start + secs(20));
    assert_eq!(time.next_end(), None);
    assert!(time.used_up(start + secs(500)).is_empty());
    time.run(&key, start + secs(500));
    assert_eq!(time.next_end(), Some(start + secs(540)));

    // Still open, it keeps what it used; closed, it is forgotten.
    let tasks = [due(7, 16, 0)];
    let rows = plan(&[], &tasks, &[], at(9, 0), &Madrid);
    time.keep_open(&rows);
    assert_eq!(time.next_end(), Some(start + secs(540)));
    time.run(&[], start + secs(510));
    time.keep_open(&close(&rows, &key[0], State::Answered, at(16, 0)));
    time.run(&key, start + secs(600));
    assert_eq!(time.next_end(), Some(start + secs(660)));
}

/// AC-6, AC-17 (R-2, R-15, #1405): a reminder answered in the ten minutes before the due time
/// silences it for good, also when a flight west puts the hour ahead again; one answered outside
/// them never does, also when a flight east makes that answer fall inside them.
#[test]
fn a_flight_does_not_change_what_an_answered_reminder_silences() {
    // The alert ahead of it now falls before the reminder, so it stays out (R-5).
    let east = [("on-time".into(), at(16, 0))];
    // Madrid is UTC+1: six hours west, and six hours east.
    for (due_hour, there, left) in [(16, Fixed(-5), &[][..]), (22, Fixed(7), &east[..])] {
        let now = at(15, 0);
        let length = SignedDuration::minutes(55);
        let tasks = [put_off(
            &due(1, due_hour, 0),
            Reminder::after(now, length),
            now,
        )];
        let rows = plan(&[], &tasks, &[], now, &Madrid);
        let reminder = rows.iter().find(|r| r.at == at(15, 55)).unwrap();
        // The answer comes before the plane, so a plan in the new zone finds it written down.
        let rows = close(&rows, &reminder.key, State::Answered, at(15, 55));
        let rows = plan(&rows, &tasks, &[], at(15, 55), &Madrid);
        let rows = plan(&rows, &tasks, &[], at(15, 56), &there);
        assert_eq!(to_come(&rows), left, "due at {due_hour}:00");
    }
}

// --- Settings and the pause (slice 7) ------------------------------------------------------------

/// [`plan`] by `rules`.
fn plan_by(
    rules: Rules,
    rows: &[Row],
    tasks: &[Task],
    meetings: &[Meeting],
    now: UtcDateTime,
) -> Vec<Row> {
    let wanted = alerts::wanted(tasks, meetings, rows, &Madrid, &rules);
    reconcile(rows, &wanted, now)
}

/// Friday 27 November at an hour, as a reminder.
fn back_at(h: u8, m: u8) -> Reminder {
    let day = date(Month::November, 27);
    Reminder::on(day, Time::from_hms(h, m, 0).unwrap(), &Madrid)
}

fn todos(minutes: Option<i64>) -> Rules {
    Rules {
        todos: minutes.map(SignedDuration::minutes),
        ..Rules::default()
    }
}

/// AC-30 (R-62, R-1): the lead of the setting moves the moment still open; at the time there is none
/// ahead; what was let go stays so (R-16).
#[test]
fn the_lead_moves_the_next_moment() {
    let tasks = [due(1, 16, 0)];
    let rows = plan(&[], &tasks, &[], at(15, 20), &Madrid);
    for (minutes, first) in [(5, at(15, 55)), (15, at(15, 45)), (30, at(15, 30))] {
        let after = plan_by(todos(Some(minutes)), &rows, &tasks, &[], at(15, 20));
        assert_eq!(
            states(&after),
            [(first, State::Open), (at(16, 0), State::Open)],
            "{minutes}"
        );
    }
    let after = plan_by(todos(Some(0)), &rows, &tasks, &[], at(15, 20));
    assert_eq!(states(&after), [(at(16, 0), State::Open)]);
    // Its new time has just passed: open all the same, so it speaks at once.
    let after = plan_by(todos(Some(30)), &rows, &tasks, &[], at(15, 40));
    assert_eq!(states(&after)[0], (at(15, 30), State::Open));
    // Let go ten minutes before, it does not speak again five minutes before.
    let gone = close(&rows, &next(&rows)[0].key, State::LetGo, at(15, 51));
    let after = plan_by(todos(Some(5)), &gone, &tasks, &[], at(15, 52));
    assert_eq!(
        states(&after),
        [(at(15, 50), State::LetGo), (at(16, 0), State::Open)]
    );
}

/// AC-30 (R-62): with to-dos off a due time says nothing and a reminder the user asked for still
/// comes; on again, the moments still to come are back.
#[test]
fn a_reminder_comes_with_todos_off() {
    let put_off = put_off(&due(2, 18, 0), back_at(17, 0), at(12, 0));
    let tasks = [due(1, 16, 0), put_off];
    let rows = plan(&[], &tasks, &[], at(12, 0), &Madrid);
    assert_eq!(next(&rows).len(), 5);
    let off = plan_by(todos(None), &rows, &tasks, &[], at(12, 0));
    assert_eq!(states(&off), [(at(17, 0), State::Open)]);
    assert_eq!(plan(&off, &tasks, &[], at(12, 0), &Madrid), rows);
}

/// AC-30 (R-62, R-5): a reminder answered inside the lead of the setting silences the due time;
/// with no lead it silences nothing.
#[test]
fn an_answered_reminder_silences_by_the_lead() {
    let tasks = [put_off(&due(1, 16, 0), back_at(15, 40), at(12, 0))];
    for (minutes, silent) in [(Some(30), true), (Some(10), false), (Some(0), false)] {
        let rules = todos(minutes);
        let rows = plan_by(rules, &[], &tasks, &[], at(12, 0));
        let reminder = next(&rows)[0].key.clone();
        let rows = alerts::close(&rows, &reminder, State::Answered, at(15, 41), rules.lead());
        let on_time = rows.iter().find(|r| r.at == at(16, 0)).unwrap();
        assert_eq!(on_time.state == State::Answered, silent, "{minutes:?}");
    }
}

/// AC-30 (R-62): a meeting speaks as in its calendar, only at its join, or not at all; each change
/// takes or brings the moments still to come.
#[test]
fn meetings_follow_their_setting() {
    let meetings = [popping("weekly", at(10, 0), &[30])];
    let by = |meetings| Rules {
        meetings,
        ..Rules::default()
    };
    let rows = plan(&[], &[], &meetings, at(9, 0), &Madrid);
    let all = [(at(9, 30), State::Open), (at(9, 58), State::Open)];
    assert_eq!(states(&rows), all);
    let join = plan_by(by(MeetingAlerts::JoinOnly), &rows, &[], &meetings, at(9, 0));
    assert_eq!(states(&join), all[1..]);
    let off = plan_by(by(MeetingAlerts::Off), &join, &[], &meetings, at(9, 0));
    assert!(off.is_empty(), "{off:?}");
    assert_eq!(plan(&off, &[], &meetings, at(9, 0), &Madrid), rows);
}

/// AC-31 (R-61): a pause ends at its hour, and never lasts longer because the clock was set back.
#[test]
fn a_pause_always_ends() {
    let until = at(10, 0) + PAUSE;
    assert!(paused(until, at(10, 0)));
    assert!(paused(until, at(10, 59)));
    assert!(!paused(until, at(11, 0)));
    assert!(paused(until, at(9, 58)), "a small correction of the clock");
    assert!(!paused(until, at(8, 0)), "set back two hours");
}
