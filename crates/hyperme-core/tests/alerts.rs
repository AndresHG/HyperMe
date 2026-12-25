//! Spec 1291, slice 1: which moments a to-do and a meeting have, and what a plan does to those
//! already written down. Tests cite `specs/1291-alerts/spec.md`.

use hyperme_core::alerts::{Moment, Row, State, close, meetings_ahead, next, reconcile, wanted};
use hyperme_core::schedule::Zone;
use hyperme_core::sync::{Event, Meeting};
use hyperme_core::tasks::{Due, Source, Status, Task, TaskId};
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
    }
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
