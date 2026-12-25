//! Slice A1 of specs/232-calendar: the range model (events and tasks by local day, order,
//! overlap columns, the now line and week maths), pure and without a window. Event titles and
//! names are invented. Tests cite `specs/232-calendar/spec.md`.

use hyperme_core::calendar::{self, Entry, View};
use hyperme_core::schedule::Zone;
use hyperme_core::sync::Event;
use hyperme_core::tasks::{Due, Status, Task};
use time::{Date, Duration, Month, Time, UtcDateTime, UtcOffset, Weekday};

/// Madrid in winter, UTC+1.
struct Plus1;

impl Zone for Plus1 {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::from_hms(1, 0, 0).unwrap()
    }
}

/// Madrid: one hour east of UTC in winter, two in summer. In 2026 summer time starts on Sunday
/// 29 March at 01:00 UTC (02:00 becomes 03:00) and ends on Sunday 25 October at 01:00 UTC
/// (03:00 summer time becomes 02:00).
struct Madrid;

impl Zone for Madrid {
    fn offset_at(&self, at: UtcDateTime) -> UtcOffset {
        let starts = UtcDateTime::from_unix_timestamp(1_774_746_000).unwrap();
        let ends = UtcDateTime::from_unix_timestamp(1_792_890_000).unwrap();
        UtcOffset::from_hms(if at >= starts && at < ends { 2 } else { 1 }, 0, 0).unwrap()
    }
}

fn dec(day: u8) -> Date {
    Date::from_calendar_date(2026, Month::December, day).unwrap()
}

/// A local Madrid winter time (UTC+1) on a December day, as UTC.
fn local(day: u8, h: u8, m: u8) -> UtcDateTime {
    UtcDateTime::new(dec(day), Time::from_hms(h, m, 0).unwrap()) - Duration::hours(1)
}

fn timed(account: &str, id: &str, title: &str, start: UtcDateTime, end: UtcDateTime) -> Event {
    Event {
        account: account.to_owned(),
        id: id.to_owned(),
        calendar: None,
        title: title.to_owned(),
        start,
        end,
        all_day: false,
        url: None,
        status: Some("confirmed".to_owned()),
        organizer: None,
        attendees: Vec::new(),
        popups: None,
        response: None,
        kind: None,
    }
}

/// An all-day event from local midnight of `first` to local midnight of `after` (exclusive),
/// as the pull stores it.
fn all_day(account: &str, id: &str, title: &str, first: u8, after: u8) -> Event {
    Event {
        all_day: true,
        ..timed(account, id, title, local(first, 0, 0), local(after, 0, 0))
    }
}

fn task(id: i64, title: &str, day: Option<Date>, due: Option<Due>) -> Task {
    Task {
        day,
        due,
        ..Task::new(id, title, 0, dec(1))
    }
}

fn titles_timed(day: &calendar::Day) -> Vec<(&str, u16, u16, usize, usize)> {
    day.timed
        .iter()
        .map(|t| {
            let title = match &t.entry {
                Entry::Event(e) => e.title.as_str(),
                Entry::Task(t) => t.title.as_str(),
            };
            (title, t.start, t.end, t.column, t.columns)
        })
        .collect()
}

/// A fixed week (Monday 30 November to Sunday 6 December 2026) over two accounts.
fn week_events() -> Vec<Event> {
    vec![
        timed(
            "google:personal",
            "e1",
            "Team call",
            local(1, 9, 0),
            local(1, 9, 30),
        ),
        timed(
            "google:work",
            "e2",
            "Design review",
            local(1, 10, 0),
            local(1, 11, 30),
        ),
        timed(
            "google:personal",
            "e3",
            "Lunch with Sam",
            local(1, 10, 30),
            local(1, 12, 0),
        ),
        Event {
            status: Some("cancelled".to_owned()),
            ..timed(
                "google:work",
                "e4",
                "Cancelled sync",
                local(1, 14, 0),
                local(1, 15, 0),
            )
        },
        all_day("google:work", "e5", "Offsite", 2, 4),
        timed(
            "google:personal",
            "e6",
            "Dentist",
            local(3, 16, 0),
            local(3, 16, 45),
        ),
    ]
}

fn week_tasks() -> Vec<Task> {
    vec![
        task(1, "Buy stamps", Some(dec(1)), None),
        task(
            2,
            "Send the draft",
            Some(dec(1)),
            Some(Due {
                date: dec(1),
                time: Some(Time::from_hms(10, 15, 0).unwrap()),
            }),
        ),
        task(3, "Water plants", Some(dec(3)), None),
        // Due only, with no planned day: shown on its due day.
        task(
            4,
            "Pay invoice",
            None,
            Some(Due {
                date: dec(2),
                time: None,
            }),
        ),
        Task {
            status: Status::Dropped,
            ..task(5, "Dropped idea", Some(dec(1)), None)
        },
        // Outside the week.
        task(6, "Next week", Some(dec(8)), None),
    ]
}

fn nov(day: u8) -> Date {
    Date::from_calendar_date(2026, Month::November, day).unwrap()
}

/// R-3, R-11: a week runs Monday to Sunday; Day is one day; moving steps a day or a week.
#[test]
fn week_maths() {
    assert_eq!(calendar::week_start(dec(2)), nov(30));
    assert_eq!(calendar::week_start(nov(30)), nov(30));
    assert_eq!(calendar::week_start(dec(6)), nov(30));
    assert_eq!(calendar::week_start(dec(7)), dec(7));
    assert_eq!(calendar::week_start(dec(7)).weekday(), Weekday::Monday);
    assert_eq!(calendar::range(View::Week, dec(2)), (nov(30), dec(7)));
    assert_eq!(calendar::range(View::Day, dec(2)), (dec(2), dec(3)));
    assert_eq!(calendar::step(View::Day, dec(2), 1), dec(3));
    assert_eq!(calendar::step(View::Day, dec(1), -1), nov(30));
    assert_eq!(calendar::step(View::Week, dec(2), 1), dec(9));
    assert_eq!(
        calendar::step(View::Week, dec(2), -10),
        dec(2) - Duration::weeks(10)
    );
    // The bounds a store is read with: local midnights, as UTC.
    assert_eq!(
        calendar::utc_bounds(nov(30), dec(7), &Plus1),
        (
            UtcDateTime::new(nov(29), Time::from_hms(23, 0, 0).unwrap()),
            UtcDateTime::new(dec(6), Time::from_hms(23, 0, 0).unwrap()),
        )
    );
}

/// AC-2 (R-3, R-6, R-7): Week puts all-day events and tasks without a due time in their day's
/// strip, timed events at their time and length, tasks with a due time as a 30-minute item at
/// that time, overlapping items side by side, and no cancelled event.
#[test]
fn week_places_each_item_in_its_day() {
    let (from, to) = calendar::range(View::Week, dec(2));
    let now = local(20, 8, 0);
    let week = calendar::layout(from, to, &week_events(), &week_tasks(), now, &Plus1);
    let days: Vec<Date> = week.iter().map(|d| d.day).collect();
    assert_eq!(
        days,
        (0..7)
            .map(|n| nov(30) + Duration::days(n))
            .collect::<Vec<_>>()
    );

    // Tuesday 1 December: three events, two of them overlapping a task with a due time.
    let tuesday = &week[1];
    assert_eq!(
        titles_timed(tuesday),
        [
            ("Team call", 540, 570, 0, 1),
            ("Design review", 600, 690, 0, 3),
            ("Send the draft", 615, 645, 1, 3),
            ("Lunch with Sam", 630, 720, 2, 3),
        ]
    );
    let strip: Vec<&str> = tuesday.tasks.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(strip, ["Buy stamps"], "no dropped task, no timed task");
    assert!(tuesday.all_day.is_empty());

    // The two-day all-day event shows in both days' strips, and not on the day after.
    let offsite = |d: &calendar::Day| d.all_day.iter().any(|e| e.title == "Offsite");
    assert!(offsite(&week[2]) && offsite(&week[3]) && !offsite(&week[4]));
    let wednesday: Vec<&str> = week[2].tasks.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(
        wednesday,
        ["Pay invoice"],
        "a due-only task shows on its due day"
    );
    assert_eq!(titles_timed(&week[3]), [("Dentist", 960, 1005, 0, 1)]);
    let thursday: Vec<&str> = week[3].tasks.iter().map(|t| t.title.as_str()).collect();
    assert_eq!(thursday, ["Water plants"]);

    // No cancelled event, no task from outside the week, anywhere.
    for day in &week {
        assert!(titles_timed(day).iter().all(|t| t.0 != "Cancelled sync"));
        assert!(day.tasks.iter().all(|t| t.title != "Next week"));
        assert_eq!(day.now, None, "today is not in this week");
    }
}

/// AC-3 (R-4, R-7): Day view of one day holds the same items at the same times, with the same
/// strip, as that day's Week column; a task at an event's time gets its own column beside it,
/// never under or inside the event.
#[test]
fn day_is_one_week_column() {
    let now = local(1, 11, 20);
    let (from, to) = calendar::range(View::Week, dec(1));
    let week = calendar::layout(from, to, &week_events(), &week_tasks(), now, &Plus1);
    for n in 0..7 {
        let day = nov(30) + Duration::days(n);
        let (from, to) = calendar::range(View::Day, day);
        let one = calendar::layout(from, to, &week_events(), &week_tasks(), now, &Plus1);
        assert_eq!(one.len(), 1);
        assert_eq!(one[0], week[n as usize], "{day}");
    }
    let tuesday = &week[1];
    let chip = tuesday
        .timed
        .iter()
        .find(|t| matches!(&t.entry, Entry::Task(t) if t.title == "Send the draft"))
        .unwrap();
    for event in tuesday
        .timed
        .iter()
        .filter(|t| matches!(t.entry, Entry::Event(_)))
    {
        if event.start < chip.end && chip.start < event.end {
            assert_ne!(
                event.column, chip.column,
                "a task never sits inside an event"
            );
        }
    }
}

/// AC-4, positions (R-5): at 11:20 on Tuesday the line is in Tuesday's column at 11:20 and in
/// no other; Tuesday's 9:00 event is past and the 11:30 one is not; Wednesday has no line.
#[test]
fn now_line_and_past_events() {
    let now = local(1, 11, 20);
    let (from, to) = calendar::range(View::Week, dec(1));
    let week = calendar::layout(from, to, &week_events(), &week_tasks(), now, &Plus1);
    let lines: Vec<Option<u16>> = week.iter().map(|d| d.now).collect();
    assert_eq!(lines, [None, Some(680), None, None, None, None, None]);

    let past: Vec<(&str, bool)> = week[1]
        .timed
        .iter()
        .filter_map(|t| match &t.entry {
            Entry::Event(e) => Some((e.title.as_str(), t.past)),
            Entry::Task(_) => None,
        })
        .collect();
    assert_eq!(
        past,
        [
            ("Team call", true),
            ("Design review", false),
            ("Lunch with Sam", false)
        ]
    );

    let wednesday = calendar::layout(dec(2), dec(3), &week_events(), &[], now, &Plus1);
    assert_eq!(wednesday[0].now, None);
    assert!(wednesday[0].timed.iter().all(|t| !t.past));
    let monday = calendar::layout(nov(30), dec(1), &week_events(), &[], now, &Plus1);
    assert_eq!(monday[0].now, None);

    // Issue #1363, AC-2: seen the next day, Tuesday's events are not past: only today's are.
    let next_day = calendar::layout(from, to, &week_events(), &[], local(2, 11, 20), &Plus1);
    assert_eq!(next_day[1].timed.len(), 3);
    assert!(next_day[1].timed.iter().all(|t| !t.past));
}

/// Design, "The range model": an event that crosses midnight is cut at the day's edge on each
/// day; one that ends at midnight stays on its own day.
#[test]
fn events_crossing_midnight_are_cut() {
    let events = vec![
        timed(
            "google:work",
            "n1",
            "Night shift",
            local(1, 22, 0),
            local(2, 2, 0),
        ),
        timed(
            "google:work",
            "n2",
            "Late call",
            local(2, 23, 0),
            local(3, 0, 0),
        ),
    ];
    let days = calendar::layout(dec(1), dec(4), &events, &[], local(20, 0, 0), &Plus1);
    assert_eq!(titles_timed(&days[0]), [("Night shift", 1320, 1440, 0, 1)]);
    assert_eq!(
        titles_timed(&days[1]),
        [
            ("Night shift", 0, 120, 0, 1),
            ("Late call", 1380, 1440, 0, 1)
        ]
    );
    assert!(
        days[2].timed.is_empty(),
        "ending at midnight is not on the next day"
    );
}

/// Design, "The range model": a day when summer time ends has 25 hours; positions use the local
/// wall clock, so 09:00 is at 540 before and after the change, and the week still starts on
/// Monday's local midnight.
#[test]
fn a_week_across_the_end_of_summer_time() {
    let oct = |d: u8| Date::from_calendar_date(2026, Month::October, d).unwrap();
    let at = |d: u8, h: u8, offset: i64| {
        UtcDateTime::new(oct(d), Time::from_hms(h, 0, 0).unwrap()) - Duration::hours(offset)
    };
    let events = vec![
        timed("google:work", "s1", "Standup", at(24, 9, 2), at(24, 10, 2)),
        timed("google:work", "s2", "Brunch", at(25, 9, 1), at(25, 10, 1)),
        timed("google:work", "s3", "Standup", at(26, 9, 1), at(26, 10, 1)),
    ];
    let (from, to) = calendar::range(View::Week, oct(25));
    assert_eq!((from, to), (oct(19), oct(26)));
    let (start, end) = calendar::utc_bounds(from, to, &Madrid);
    assert_eq!(start, at(19, 0, 2));
    assert_eq!(end, at(26, 0, 1));
    let week = calendar::layout(from, to, &events, &[], at(25, 12, 1), &Madrid);
    assert_eq!(titles_timed(&week[5]), [("Standup", 540, 600, 0, 1)]);
    assert_eq!(titles_timed(&week[6]), [("Brunch", 540, 600, 0, 1)]);
    assert_eq!(week[6].now, Some(720));
    let next = calendar::layout(oct(26), oct(27), &events, &[], at(25, 12, 1), &Madrid);
    assert_eq!(titles_timed(&next[0]), [("Standup", 540, 600, 0, 1)]);
}

/// Overlap columns are greedy: a third item that starts after the first ended reuses its
/// column, and the cluster keeps its width; a later separate item gets the full width.
#[test]
fn overlap_columns_are_greedy() {
    let events = vec![
        timed("google:work", "a", "Alpha", local(1, 9, 0), local(1, 10, 0)),
        timed(
            "google:work",
            "b",
            "Bravo",
            local(1, 9, 30),
            local(1, 11, 0),
        ),
        timed(
            "google:work",
            "c",
            "Charlie",
            local(1, 10, 0),
            local(1, 10, 30),
        ),
        timed(
            "google:work",
            "d",
            "Delta",
            local(1, 13, 0),
            local(1, 14, 0),
        ),
        // The same event twice (cache and fetch) is shown once.
        timed(
            "google:work",
            "d",
            "Delta",
            local(1, 13, 0),
            local(1, 14, 0),
        ),
    ];
    let days = calendar::layout(dec(1), dec(2), &events, &[], local(20, 0, 0), &Plus1);
    assert_eq!(
        titles_timed(&days[0]),
        [
            ("Alpha", 540, 600, 0, 2),
            ("Bravo", 570, 660, 1, 2),
            ("Charlie", 600, 630, 0, 2),
            ("Delta", 780, 840, 0, 1),
        ]
    );
}

/// Review of PR 408 (design, "The range model"): on the days summer time starts or ends, local
/// midnight keeps the offset in force at midnight, not the one at noon. Day view of Sunday 25
/// October starts at 22:00 UTC the day before (midnight is still summer time), so an event at
/// 00:15 is inside it; Day view of Saturday 28 March ends at 23:00 UTC (midnight is still
/// winter time), so an event from 23:00 to 24:00 is inside it.
#[test]
fn daylight_saving_days_keep_their_midnights() {
    let day = |m: Month, d: u8| Date::from_calendar_date(2026, m, d).unwrap();
    let utc = |m: Month, d: u8, h: u8, min: u8| {
        UtcDateTime::new(day(m, d), Time::from_hms(h, min, 0).unwrap())
    };

    let (start, end) =
        calendar::utc_bounds(day(Month::October, 25), day(Month::October, 26), &Madrid);
    assert_eq!(start, utc(Month::October, 24, 22, 0));
    assert_eq!(end, utc(Month::October, 25, 23, 0));
    let early = timed(
        "google:work",
        "e1",
        "Late film",
        utc(Month::October, 24, 22, 15),
        utc(Month::October, 24, 23, 0),
    );
    assert!(early.start >= start && early.start < end);
    let sunday = calendar::layout(
        day(Month::October, 25),
        day(Month::October, 26),
        &[early],
        &[],
        utc(Month::October, 25, 12, 0),
        &Madrid,
    );
    assert_eq!(titles_timed(&sunday[0]), [("Late film", 15, 60, 0, 1)]);

    let (start, end) = calendar::utc_bounds(day(Month::March, 28), day(Month::March, 29), &Madrid);
    assert_eq!(start, utc(Month::March, 27, 23, 0));
    assert_eq!(end, utc(Month::March, 28, 23, 0));
    let late = timed(
        "google:work",
        "l1",
        "Night call",
        utc(Month::March, 28, 22, 0),
        utc(Month::March, 28, 23, 0),
    );
    assert!(late.start >= start && late.end <= end);
    let saturday = calendar::layout(
        day(Month::March, 28),
        day(Month::March, 29),
        &[late],
        &[],
        utc(Month::March, 28, 12, 0),
        &Madrid,
    );
    assert_eq!(
        titles_timed(&saturday[0]),
        [("Night call", 1380, 1440, 0, 1)]
    );
}

// --- Week's bars (issue #1378) ----------------------------------------------------------------

fn ymd(year: i32, month: u8, day: u8) -> Date {
    Date::from_calendar_date(year, Month::try_from(month).unwrap(), day).unwrap()
}

/// An all-day event of Madrid's local days, the last one included, as the pull stores it: from the
/// first day's local midnight to the midnight after the last.
fn leave(id: &str, first: Date, last: Date) -> Event {
    let (start, end) = calendar::utc_bounds(first, last + Duration::days(1), &Madrid);
    Event {
        all_day: true,
        ..timed("google:work", id, id, start, end)
    }
}

/// Each bar of the week of `day` as (id, first day, last day, row, before, after).
fn week_bars(day: Date, events: &[Event]) -> Vec<(String, Date, Date, usize, bool, bool)> {
    let (from, to) = calendar::range(View::Week, day);
    let (now, _) = calendar::utc_bounds(day, day, &Madrid);
    let days = calendar::layout(from, to, events, &[], now, &Madrid);
    calendar::bars(&days, &Madrid)
        .into_iter()
        .map(|b| {
            let last = days[b.first + b.days - 1].day;
            (
                b.event.id,
                days[b.first].day,
                last,
                b.row,
                b.before,
                b.after,
            )
        })
        .collect()
}

/// #1378 AC-2, AC-3: a bar covers exactly the event's days in the week, by written-out dates, and
/// says at which edge it is cut. Each day is also what a day read alone (Day view) lists.
#[test]
fn bars_cover_the_events_days() {
    // The week's day, the event's first and last day, the bar's first and last day, cut at each
    // edge.
    let cases = [
        // Inside the week.
        (
            (2026, 12, 9),
            [(2026, 12, 9), (2026, 12, 11)],
            [(2026, 12, 9), (2026, 12, 11)],
            (false, false),
        ),
        // Monday to Sunday: its own ends at both edges.
        (
            (2026, 12, 9),
            [(2026, 12, 7), (2026, 12, 13)],
            [(2026, 12, 7), (2026, 12, 13)],
            (false, false),
        ),
        // Began before the week; and only its last day is in it.
        (
            (2026, 12, 9),
            [(2026, 12, 3), (2026, 12, 8)],
            [(2026, 12, 7), (2026, 12, 8)],
            (true, false),
        ),
        (
            (2026, 12, 9),
            [(2026, 12, 6), (2026, 12, 7)],
            [(2026, 12, 7), (2026, 12, 7)],
            (true, false),
        ),
        // Goes on after it; and only its first day is in it.
        (
            (2026, 12, 9),
            [(2026, 12, 12), (2026, 12, 15)],
            [(2026, 12, 12), (2026, 12, 13)],
            (false, true),
        ),
        (
            (2026, 12, 9),
            [(2026, 12, 13), (2026, 12, 14)],
            [(2026, 12, 13), (2026, 12, 13)],
            (false, true),
        ),
        // Both.
        (
            (2026, 12, 9),
            [(2026, 11, 30), (2026, 12, 20)],
            [(2026, 12, 7), (2026, 12, 13)],
            (true, true),
        ),
        // A month's end (Monday 28 September to Sunday 4 October) and a year's end.
        (
            (2026, 9, 30),
            [(2026, 9, 30), (2026, 10, 2)],
            [(2026, 9, 30), (2026, 10, 2)],
            (false, false),
        ),
        (
            (2026, 12, 31),
            [(2026, 12, 30), (2027, 1, 2)],
            [(2026, 12, 30), (2027, 1, 2)],
            (false, false),
        ),
        // Over the 23-hour Sunday 29 March and the 25-hour Sunday 25 October, on both sides.
        (
            (2026, 3, 28),
            [(2026, 3, 27), (2026, 3, 30)],
            [(2026, 3, 27), (2026, 3, 29)],
            (false, true),
        ),
        (
            (2026, 3, 30),
            [(2026, 3, 27), (2026, 3, 30)],
            [(2026, 3, 30), (2026, 3, 30)],
            (true, false),
        ),
        (
            (2026, 10, 24),
            [(2026, 10, 23), (2026, 10, 26)],
            [(2026, 10, 23), (2026, 10, 25)],
            (false, true),
        ),
        (
            (2026, 10, 26),
            [(2026, 10, 23), (2026, 10, 26)],
            [(2026, 10, 26), (2026, 10, 26)],
            (true, false),
        ),
        (
            (2026, 10, 24),
            [(2026, 10, 24), (2026, 10, 25)],
            [(2026, 10, 24), (2026, 10, 25)],
            (false, false),
        ),
    ];
    let date = |(y, m, d): (i32, u8, u8)| ymd(y, m, d);
    for (day, [first, last], [bar_first, bar_last], (before, after)) in cases {
        let events = [leave("Leave", date(first), date(last))];
        let (bar_first, bar_last) = (date(bar_first), date(bar_last));
        assert_eq!(
            week_bars(date(day), &events),
            [("Leave".to_owned(), bar_first, bar_last, 0, before, after)],
            "{first:?} to {last:?}"
        );
        let (from, to) = calendar::range(View::Week, date(day));
        let mut one = from;
        while one < to {
            let (now, _) = calendar::utc_bounds(one, one, &Madrid);
            let alone = calendar::layout(one, one + Duration::days(1), &events, &[], now, &Madrid);
            let listed = !alone[0].all_day.is_empty();
            assert_eq!(
                listed,
                one >= bar_first && one <= bar_last,
                "{one}, {last:?}"
            );
            one += Duration::days(1);
        }
    }
}

/// #1378 AC-2: an event outside the week has no bar, a timed one over several days neither, one of
/// no length is a bar of its one day, and a cancelled one shows nowhere.
#[test]
fn bars_of_events_with_no_length_or_not_shown() {
    let day = ymd(2026, 12, 9);
    let whole = leave("Leave", day, day);
    let events = [
        leave("Before", ymd(2026, 12, 1), ymd(2026, 12, 6)),
        leave("After", ymd(2026, 12, 14), ymd(2026, 12, 16)),
        Event {
            all_day: false,
            ..leave("Timed", ymd(2026, 12, 8), ymd(2026, 12, 11))
        },
        Event {
            status: Some("cancelled".to_owned()),
            ..leave("Cancelled", day, day)
        },
        Event {
            id: "Empty".to_owned(),
            end: whole.start,
            ..whole
        },
    ];
    assert_eq!(
        week_bars(day, &events),
        [("Empty".to_owned(), day, day, 0, false, false)]
    );
}

/// #1378 AC-4: rows go by first day shown, then the longer, then title, account and id; each bar
/// takes the first row free on all its days, whatever order the events come in.
#[test]
fn bars_keep_one_row() {
    let dec = |d: u8| ymd(2026, 12, d);
    let mut events = vec![
        // Four from last week that end on Monday 7 do not push the week-long one down.
        leave("A", dec(5), dec(7)),
        leave("B", dec(4), dec(7)),
        leave("C", dec(3), dec(7)),
        leave("D", dec(2), dec(7)),
        leave("Fair", dec(7), dec(11)),
        // Free from Tuesday: the first rows, one after another on the same row.
        leave("Trip", dec(8), dec(9)),
        leave("Visit", dec(9), dec(10)),
        leave("Offsite", dec(10), dec(10)),
    ];
    let want = [
        ("Fair", 7, 11, 0, false, false),
        ("A", 7, 7, 1, true, false),
        ("B", 7, 7, 2, true, false),
        ("C", 7, 7, 3, true, false),
        ("D", 7, 7, 4, true, false),
        ("Trip", 8, 9, 1, false, false),
        ("Visit", 9, 10, 2, false, false),
        ("Offsite", 10, 10, 1, false, false),
    ]
    .map(|(id, first, last, row, before, after)| {
        (id.to_owned(), dec(first), dec(last), row, before, after)
    });
    assert_eq!(week_bars(dec(9), &events), want);
    events.reverse();
    assert_eq!(week_bars(dec(9), &events), want);

    // The same event in two accounts is two bars; the same title goes by account, then id.
    let twin = |account: &str, id: &str| Event {
        account: account.to_owned(),
        title: "Holiday".to_owned(),
        ..leave(id, dec(9), dec(10))
    };
    let twins = [
        twin("google:work", "h1"),
        twin("google:personal", "h2"),
        twin("google:personal", "h1"),
    ];
    let days = calendar::layout(dec(7), dec(14), &twins, &[], local(9, 9, 0), &Madrid);
    let rows: Vec<_> = calendar::bars(&days, &Madrid)
        .into_iter()
        .map(|b| (b.event.account, b.event.id, b.first, b.days, b.row))
        .collect();
    let bar = |account: &str, id: &str, row| (account.to_owned(), id.to_owned(), 2, 2, row);
    assert_eq!(
        rows,
        [
            bar("google:personal", "h1", 0),
            bar("google:personal", "h2", 1),
            bar("google:work", "h1", 2),
        ]
    );
}
