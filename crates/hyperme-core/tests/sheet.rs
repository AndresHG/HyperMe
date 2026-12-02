//! Spec 391 slice 2: the quick sheet's model. Tests cite `specs/391-dot-quick-sheet/spec.md`:
//! AC-5 (rows, counts, empty lines, opening tab), AC-6 (waiting sources, Review, no command that
//! approves, sends or creates) and AC-7 (build time).

use std::time::Instant;

use hyperme_core::brief::{Meeting, Now};
use hyperme_core::sheet::{
    Action, ChatTurn, ConnectorWait, Content, Dictation, LastClosed, Place, SheetNow, Sources,
    SuggestionWait, Tab, Thread, WaitingSource, model, opening_tab,
};
use hyperme_core::tasks::{DayRules, Due, Status, Task, TaskId};
use time::{Date, Month, Time};

fn day(d: u8) -> Date {
    Date::from_calendar_date(2026, Month::December, d).unwrap()
}
const TUE: u8 = 1;
const WED: u8 = 2;

fn hm(h: u8, m: u8) -> Time {
    Time::from_hms(h, m, 0).unwrap()
}

/// Wednesday began at this instant (Unix ms).
const BEGAN: i64 = 50_000_000;

fn now_at(time: Time) -> SheetNow {
    SheetNow {
        day: Now {
            today: day(WED),
            day_began_ms: BEGAN,
            rules: DayRules::default(),
            morning_shown_ms: None,
            today_seen_ms: None,
        },
        time,
    }
}

fn now() -> SheetNow {
    now_at(hm(10, 0))
}

fn task(id: TaskId, title: &str) -> Task {
    let mut t = Task::new(id, title, BEGAN - 1000 + id, day(TUE));
    t.day = Some(day(WED));
    t
}

fn meeting(title: &str, start: Time, end: Time, link: Option<&str>) -> Meeting {
    Meeting {
        title: title.to_owned(),
        start,
        end,
        account: Some("google:personal".to_owned()),
        link: link.map(str::to_owned),
    }
}

fn dictation(id: i64, text: &str) -> Dictation {
    Dictation {
        id,
        started_ms: id * 1000,
        text: Some(text.to_owned()),
        failed: false,
        has_audio: true,
    }
}

fn empty() -> Sources<'static> {
    Sources {
        snapshot: &[],
        meetings: &[],
        connectors: &[],
        suggestions: &[],
        proposals: 0,
        thread: None,
        dictations: &[],
    }
}

fn today_titles(content: &Content) -> Vec<&str> {
    match content {
        Content::Today(t) => t.tasks.iter().map(|l| l.title.as_str()).collect(),
        other => panic!("not Today: {other:?}"),
    }
}

/// AC-5, R-18: Today shows the next event that has not ended, then the open tasks, overdue and
/// timed first, then the done ones folded into a count; the tab's count is its open tasks.
#[test]
fn today_shows_the_next_event_then_open_tasks_then_the_done_count() {
    let mut overdue = task(1, "Pay the invoice");
    overdue.due = Some(Due {
        date: day(TUE),
        time: None,
    });
    let mut timed = task(2, "Call the bank");
    timed.due = Some(Due {
        date: day(WED),
        time: Some(hm(15, 0)),
    });
    let planned = task(3, "Write the report");
    let mut done = task(4, "Book the train");
    done.status = Status::Done;
    done.finished_at = Some(BEGAN + 10);
    let snapshot = [planned, timed, overdue, done];
    let meetings = [
        meeting("Stand-up", hm(9, 0), hm(9, 15), None),
        meeting(
            "Design review",
            hm(10, 12),
            hm(11, 0),
            Some("https://meet.example/abc"),
        ),
        meeting("Lunch", hm(13, 0), hm(14, 0), None),
    ];
    let sources = Sources {
        snapshot: &snapshot,
        meetings: &meetings,
        ..empty()
    };

    let view = model(Tab::Today, &sources, &now());
    assert_eq!(view.tab, Tab::Today);
    assert_eq!(view.date, day(WED));
    assert_eq!(view.counts.today, 3);
    assert_eq!(view.empty, None);
    let Content::Today(today) = &view.content else {
        panic!("{:?}", view.content)
    };
    let next = today.next.as_ref().expect("an event");
    assert_eq!(next.title, "Design review");
    assert_eq!(next.start, hm(10, 12));
    assert_eq!(next.starts_in_minutes, Some(12));
    assert!(!next.started);
    assert_eq!(next.join.as_deref(), Some("https://meet.example/abc"));
    assert_eq!(
        today_titles(&view.content),
        ["Pay the invoice", "Call the bank", "Write the report"]
    );
    assert_eq!(today.done, 1);
}

/// AC-5, R-18: an event under way is the next one and says so; "in N min" only under an hour;
/// no event once the day's last one has ended, or without a calendar.
#[test]
fn the_next_event_is_under_way_or_later_or_absent() {
    let meetings = [
        meeting("Planning", hm(9, 30), hm(10, 30), None),
        meeting("One to one", hm(16, 0), hm(16, 30), None),
    ];
    let sources = Sources {
        meetings: &meetings,
        ..empty()
    };
    let view = model(Tab::Today, &sources, &now());
    let Content::Today(today) = &view.content else {
        panic!()
    };
    let next = today.next.as_ref().unwrap();
    assert_eq!(next.title, "Planning");
    assert!(next.started);
    assert_eq!(next.starts_in_minutes, None);
    assert_eq!(view.empty, None, "an event is something to show");

    let view = model(Tab::Today, &sources, &now_at(hm(11, 0)));
    let Content::Today(today) = &view.content else {
        panic!()
    };
    let next = today.next.as_ref().unwrap();
    assert_eq!(next.title, "One to one");
    assert_eq!(next.starts_in_minutes, None, "five hours away");
    assert!(next.join.is_none());

    let view = model(Tab::Today, &sources, &now_at(hm(17, 0)));
    let Content::Today(today) = &view.content else {
        panic!()
    };
    assert!(today.next.is_none());

    let view = model(Tab::Today, &empty(), &now());
    let Content::Today(today) = &view.content else {
        panic!()
    };
    assert!(today.next.is_none(), "no calendar, no event");
}

/// AC-5, R-18, R-25: each task row's main action marks it done; the event's is Join when it has
/// a link.
#[test]
fn a_task_row_marks_it_done_and_an_event_joins() {
    let snapshot = [task(7, "Water the plants")];
    let meetings = [meeting(
        "Retro",
        hm(10, 30),
        hm(11, 0),
        Some("https://meet.example/r"),
    )];
    let sources = Sources {
        snapshot: &snapshot,
        meetings: &meetings,
        ..empty()
    };
    let view = model(Tab::Today, &sources, &now());
    let rows = view.rows();
    assert_eq!(
        rows.iter().map(|r| r.main.clone()).collect::<Vec<_>>(),
        [
            Action::Join("https://meet.example/r".to_owned()),
            Action::MarkDone(7)
        ]
    );
}

/// AC-5, R-22: each tab with nothing to show says its one line.
#[test]
fn empty_tabs_say_one_line() {
    let lines: Vec<_> = Tab::ALL
        .iter()
        .map(|tab| model(*tab, &empty(), &now()).empty)
        .collect();
    assert_eq!(
        lines,
        [
            Some("Nothing for today yet. Ask “Hyper, add a task …”"),
            Some("Nothing waiting"),
            Some("No chats yet"),
            Some("No dictations yet"),
        ]
    );
    let counts = model(Tab::Chat, &empty(), &now()).counts;
    assert_eq!((counts.today, counts.waiting), (0, 0));
}

/// AC-5, R-22: tasks done today are something to show, so Today is not empty with only them.
#[test]
fn today_with_only_done_tasks_is_not_empty() {
    let mut done = task(1, "Send the slides");
    done.status = Status::Done;
    done.finished_at = Some(BEGAN + 5);
    let snapshot = [done];
    let sources = Sources {
        snapshot: &snapshot,
        ..empty()
    };
    let view = model(Tab::Today, &sources, &now());
    assert_eq!(view.empty, None);
    assert_eq!(view.counts.today, 0);
}

/// AC-5, R-16: the counts are the same on every tab, so the tab strip does not change as the
/// user switches.
#[test]
fn counts_are_the_same_on_every_tab() {
    let mut stale = task(2, "Renew the passport");
    stale.rolled = 3;
    let snapshot = [task(1, "Reply to the landlord"), stale];
    let suggestions = [SuggestionWait {
        written: "Kubernetes".to_owned(),
        heard: "cooper netties".to_owned(),
        at_ms: 5,
    }];
    let sources = Sources {
        snapshot: &snapshot,
        suggestions: &suggestions,
        ..empty()
    };
    for tab in Tab::ALL {
        let counts = model(tab, &sources, &now()).counts;
        assert_eq!((counts.today, counts.waiting), (2, 2), "{tab:?}");
    }
}

/// AC-5, R-20: Chat shows the newest thread's turns as plain text, and its rows open Home →
/// Chat on that thread or start a new one.
#[test]
fn chat_shows_the_newest_thread() {
    let thread = Thread {
        id: 42,
        turns: vec![
            ChatTurn {
                question: "When is the dentist?".to_owned(),
                answer: Some("Thursday at 9:30.".to_owned()),
                failed: false,
            },
            ChatTurn {
                question: "And the car service?".to_owned(),
                answer: None,
                failed: true,
            },
        ],
    };
    let sources = Sources {
        thread: Some(&thread),
        ..empty()
    };
    let view = model(Tab::Chat, &sources, &now());
    assert_eq!(view.empty, None);
    let Content::Chat(Some(chat)) = &view.content else {
        panic!("{:?}", view.content)
    };
    assert_eq!(chat.thread, 42);
    assert_eq!(chat.turns, thread.turns);
    assert_eq!(chat.older, Action::Open(Place::Chat { thread: None }));
    assert_eq!(view.pop_out(), Place::Chat { thread: Some(42) });
}

/// AC-5, R-21: Dictations shows the last ten, newest first, one line each; a click copies, ⌘↵
/// pastes again, and a failed one with its audio offers Retry.
#[test]
fn dictations_shows_the_last_ten() {
    let mut all: Vec<Dictation> = (1..=12)
        .map(|id| dictation(id, &format!("Note {id}\nsecond line")))
        .collect();
    all[11].failed = true;
    all[11].text = None;
    all[10].failed = true;
    all[10].has_audio = false;
    all.reverse();
    let sources = Sources {
        dictations: &all,
        ..empty()
    };
    let view = model(Tab::Dictations, &sources, &now());
    let Content::Dictations(rows) = &view.content else {
        panic!("{:?}", view.content)
    };
    assert_eq!(rows.len(), 10);
    assert_eq!(
        rows.iter().map(|r| r.id).collect::<Vec<_>>(),
        (3..=12).rev().collect::<Vec<_>>()
    );
    assert_eq!(rows[2].line, "Note 10");
    assert_eq!(rows[0].line, "");

    let actions: Vec<_> = view
        .rows()
        .into_iter()
        .map(|r| (r.main, r.second))
        .collect();
    assert_eq!(actions[0], (Action::Retry(12), None));
    assert_eq!(actions[1], (Action::Copy(11), None), "failed, no audio");
    assert_eq!(actions[2], (Action::Copy(10), Some(Action::PasteAgain(10))));
}

/// AC-5, R-14 (QS-9): Waiting when the ring is on; otherwise the tab last closed today; Today
/// the first time each day.
#[test]
fn the_sheet_opens_on_waiting_then_where_it_was_left_then_today() {
    let left_on_chat_today = Some(LastClosed {
        tab: Tab::Chat,
        day: day(WED),
    });
    let left_on_chat_yesterday = Some(LastClosed {
        tab: Tab::Chat,
        day: day(TUE),
    });
    assert_eq!(
        opening_tab(true, left_on_chat_today, day(WED)),
        Tab::Waiting
    );
    assert_eq!(opening_tab(false, left_on_chat_today, day(WED)), Tab::Chat);
    assert_eq!(
        opening_tab(false, left_on_chat_yesterday, day(WED)),
        Tab::Today
    );
    assert_eq!(opening_tab(false, None, day(WED)), Tab::Today);
    assert_eq!(opening_tab(true, None, day(WED)), Tab::Waiting);
}

/// R-16, R-25: the tabs are numbered for ⌘1 to ⌘4 in the strip's order.
#[test]
fn tabs_are_numbered_in_the_strips_order() {
    assert_eq!(
        Tab::ALL.map(Tab::number),
        [1, 2, 3, 4],
        "Today, Waiting, Chat, Dictations"
    );
    assert_eq!(Tab::from_number(4), Some(Tab::Dictations));
    assert_eq!(Tab::from_number(5), None);
}

fn waiting_fixture() -> (Vec<Task>, Vec<ConnectorWait>, Vec<SuggestionWait>) {
    let mut stale = task(9, "Renew the passport");
    stale.rolled = 3;
    stale.created_at = 300;
    let mut fresh = task(10, "Not stale");
    fresh.rolled = 2;
    let connectors = vec![ConnectorWait {
        account: "google:personal".to_owned(),
        server: "gmail".to_owned(),
        summary: "Gmail asks to create a draft".to_owned(),
        at_ms: 400,
    }];
    let suggestions = vec![SuggestionWait {
        written: "Kubernetes".to_owned(),
        heard: "cooper netties".to_owned(),
        at_ms: 200,
    }];
    (vec![stale, fresh], connectors, suggestions)
}

/// AC-6, R-17, R-19: waiting items come from each 0.2 source, newest first, each with its source
/// and one line, and Review opens the place where its question lives.
#[test]
fn waiting_items_come_from_each_source_newest_first() {
    let (snapshot, connectors, suggestions) = waiting_fixture();
    let sources = Sources {
        snapshot: &snapshot,
        connectors: &connectors,
        suggestions: &suggestions,
        proposals: 2,
        ..empty()
    };
    let view = model(Tab::Waiting, &sources, &now());
    let Content::Waiting(rows) = &view.content else {
        panic!("{:?}", view.content)
    };
    let seen: Vec<_> = rows
        .iter()
        .map(|r| (r.source, r.summary.as_str(), r.review.clone()))
        .collect();
    assert_eq!(
        seen,
        [
            (
                WaitingSource::Connector,
                "Gmail asks to create a draft",
                Place::Account {
                    account: "google:personal".to_owned()
                }
            ),
            (
                WaitingSource::StaleTask,
                "Renew the passport",
                Place::Today { task: Some(9) }
            ),
            (
                WaitingSource::Dictionary,
                "cooper netties → Kubernetes",
                Place::Dictionary
            ),
            (WaitingSource::Proposals, "2 proposals", Place::Home),
        ]
    );
    assert_eq!(view.counts.waiting, 4);
    for row in view.rows() {
        assert!(matches!(row.main, Action::Open(_)), "{row:?}");
        assert_eq!(row.second, None);
    }
}

/// AC-6, R-17: no proposals in 0.2 means no proposals row; one is singular.
#[test]
fn proposals_show_only_when_there_are_some() {
    let view = model(Tab::Waiting, &empty(), &now());
    assert_eq!(view.counts.waiting, 0);
    let one = Sources {
        proposals: 1,
        ..empty()
    };
    let Content::Waiting(rows) = model(Tab::Waiting, &one, &now()).content else {
        panic!()
    };
    assert_eq!(rows[0].summary, "1 proposal");
}

/// Whether an action, done from the sheet, approves, sends or creates anything. The match has
/// no wildcard on purpose: a new action does not compile here until someone decides.
fn approves_sends_or_creates(action: &Action) -> bool {
    match action {
        // Opens a place in HyperMe, or the meeting's own link in the browser.
        Action::Open(_) | Action::Join(_) => false,
        // Changes a task on the Mac, through Home's command, with ⌘Z (R-18).
        Action::MarkDone(_) => false,
        // Copies, or pastes again, a dictation the user already made (R-21).
        Action::Copy(_) | Action::PasteAgain(_) => false,
        // Runs the user's own dictation again through their speech provider (R-21).
        Action::Retry(_) => false,
    }
}

/// AC-6, R-19: across every tab, built from every source, the model offers no command that
/// approves, sends or creates; Waiting only opens places.
#[test]
fn the_model_offers_nothing_that_approves_sends_or_creates() {
    let (mut snapshot, connectors, suggestions) = waiting_fixture();
    snapshot.push(task(11, "Plan the week"));
    let meetings = [meeting(
        "Retro",
        hm(10, 30),
        hm(11, 0),
        Some("https://meet.example/r"),
    )];
    let thread = Thread {
        id: 1,
        turns: vec![],
    };
    let mut dictations = vec![dictation(2, "Hello"), dictation(1, "")];
    dictations[1].failed = true;
    let sources = Sources {
        snapshot: &snapshot,
        meetings: &meetings,
        connectors: &connectors,
        suggestions: &suggestions,
        proposals: 1,
        thread: Some(&thread),
        dictations: &dictations,
    };
    for tab in Tab::ALL {
        let view = model(tab, &sources, &now());
        let actions: Vec<Action> = view
            .rows()
            .into_iter()
            .flat_map(|r| std::iter::once(r.main).chain(r.second))
            .collect();
        assert!(!actions.is_empty(), "{tab:?}");
        for action in &actions {
            assert!(!approves_sends_or_creates(action), "{tab:?}: {action:?}");
        }
    }
}

/// AC-6, R-27: popping out opens Home on the tab's place.
#[test]
fn popping_out_opens_the_matching_place() {
    let places: Vec<_> = Tab::ALL
        .iter()
        .map(|tab| model(*tab, &empty(), &now()).pop_out())
        .collect();
    assert_eq!(
        places,
        [
            Place::Home,
            Place::Home,
            Place::Chat { thread: None },
            Place::History
        ]
    );
}

/// 10 000 tasks in a day's snapshot: a third planned for today, some due (timed or overdue),
/// some blocked, some done today, some stale.
fn synthetic_tasks(n: i64) -> Vec<Task> {
    (1..=n)
        .map(|id| {
            let mut t = task(id, &format!("Task {id}"));
            match id % 6 {
                0 => {
                    t.due = Some(Due {
                        date: day(WED),
                        time: Some(hm((id % 24) as u8, 0)),
                    })
                }
                1 => {
                    t.due = Some(Due {
                        date: day(TUE),
                        time: None,
                    })
                }
                2 if id > 3 => t.blocked_by = vec![id - 2, id - 1],
                3 => {
                    t.status = Status::Done;
                    t.finished_at = Some(BEGAN + id);
                }
                4 => t.rolled = 3,
                _ => {}
            }
            t
        })
        .collect()
}

/// AC-7, R-28, R-32: each tab builds in under 20 ms from 10 000 tasks, 1 000 dictations and
/// 200 threads' worth of input. Release builds only (as spec 92's AC-18); run with
/// `cargo test --release -p hyperme-core --test sheet -- --nocapture --include-ignored`.
///
/// No network: `model` takes only data already read from the local stores, and `hyperme-core`
/// has no network code (lib.rs). The store reads themselves are timed in `hyperme-platform`'s
/// `sheet_reads` test.
#[test]
#[cfg_attr(debug_assertions, ignore)]
fn each_tab_builds_in_under_20_ms() {
    let snapshot = synthetic_tasks(10_000);
    let meetings: Vec<Meeting> = (8..18)
        .map(|h| meeting(&format!("Meeting {h}"), hm(h, 0), hm(h, 45), None))
        .collect();
    let dictations: Vec<Dictation> = (1..=1_000)
        .rev()
        .map(|id| dictation(id, &"word ".repeat(40)))
        .collect();
    let threads: Vec<Thread> = (1..=200)
        .map(|id| Thread {
            id,
            turns: (0..5)
                .map(|i| ChatTurn {
                    question: format!("Question {i}"),
                    answer: Some("An answer of a few sentences. ".repeat(10)),
                    failed: false,
                })
                .collect(),
        })
        .collect();
    let connectors: Vec<ConnectorWait> = (0..20)
        .map(|i| ConnectorWait {
            account: format!("google:{i}"),
            server: "gmail".to_owned(),
            summary: format!("Ask {i}"),
            at_ms: i,
        })
        .collect();
    let suggestions: Vec<SuggestionWait> = (0..200)
        .map(|i| SuggestionWait {
            written: format!("Word{i}"),
            heard: format!("word {i}"),
            at_ms: i,
        })
        .collect();
    let sources = Sources {
        snapshot: &snapshot,
        meetings: &meetings,
        connectors: &connectors,
        suggestions: &suggestions,
        proposals: 0,
        thread: threads.last(),
        dictations: &dictations,
    };
    let at = now();
    for tab in Tab::ALL {
        let mut ms: Vec<f64> = (0..21)
            .map(|_| {
                let t = Instant::now();
                let view = model(tab, &sources, &at);
                let elapsed = t.elapsed().as_secs_f64() * 1000.0;
                assert!(view.empty.is_none(), "{tab:?}");
                elapsed
            })
            .collect();
        ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let (median, max) = (ms[ms.len() / 2], ms[ms.len() - 1]);
        println!("{tab:?}, 21 runs: median {median:.3} ms, max {max:.3} ms");
        assert!(max < 20.0, "{tab:?} took {max:.3} ms");
    }
}
