//! Spec 391 slice 2: what opening the quick sheet costs on the real stores. Tests cite
//! `specs/391-dot-quick-sheet/spec.md`, AC-7 (R-28, R-32). Every store is a fresh folder under
//! the target directory; audio is synthetic.

use std::path::{Path, PathBuf};
use std::time::Instant;

use hyperme_core::brief::{Meeting, Now};
use hyperme_core::config::Retention;
use hyperme_core::schedule::Zone;
use hyperme_core::sheet::{
    ChatTurn, Dictation, SheetNow, Sources, SuggestionWait, Tab, Thread, model,
};
use hyperme_core::sync::{self, Event, EventStore};
use hyperme_core::tasks::{DayRules, Due, Finish, NewTask, Source, TaskStore};
use hyperme_core::traits::History;
use hyperme_platform::dictionary_store::DictionaryStore;
use hyperme_platform::history::{HistorySettings, SqliteHistory, TurnState};
use hyperme_platform::task_store::SqliteTaskStore;
use time::{Date, Duration, Month, Time, UtcDateTime, UtcOffset};

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("sheet_reads")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

struct Utc;

impl Zone for Utc {
    fn offset_at(&self, _at: UtcDateTime) -> UtcOffset {
        UtcOffset::UTC
    }
}

fn today() -> Date {
    Date::from_calendar_date(2026, Month::December, 2).unwrap()
}

fn hm(h: u8, m: u8) -> Time {
    Time::from_hms(h, m, 0).unwrap()
}

fn began_ms() -> i64 {
    let began = today().with_time(DayRules::default().day_start).as_utc();
    (began.unix_timestamp_nanos() / 1_000_000) as i64
}

/// How many of the 10 000 tasks belong to today; the rest are planned for later days or were
/// finished before today began, as a list kept for months looks.
const IN_TODAY: i64 = 200;

/// 10 000 tasks. Today's 200 are planned, due (timed or overdue), blocked or done today.
async fn seed_tasks(store: &SqliteTaskStore) {
    let yesterday = today().previous_day().unwrap();
    for i in 0..10_000_i64 {
        let mut task = NewTask {
            title: format!("Task {i}"),
            notes: None,
            day: Some(today()),
            due: None,
            source: Source::HyperMe,
            blocked_by: vec![],
            created_at: began_ms() - 1_000_000 + i,
            arrived_day: yesterday,
            check_date: false,
        };
        let in_today = i % (10_000 / IN_TODAY) == 0;
        let n = i / (10_000 / IN_TODAY);
        if in_today {
            match n % 5 {
                0 => {
                    task.due = Some(Due {
                        date: today(),
                        time: Some(hm((n % 24) as u8, 0)),
                    })
                }
                1 => {
                    task.due = Some(Due {
                        date: yesterday,
                        time: None,
                    })
                }
                _ => {}
            }
        } else if i % 2 == 0 {
            task.day = today().checked_add(Duration::days(1 + i % 60));
        }
        let id = store.add(task).await.unwrap();
        if in_today && n % 5 == 2 && n > 0 {
            store.block(id, id - (10_000 / IN_TODAY)).await.unwrap();
        }
        let finished = if in_today {
            (n % 5 == 3).then(|| began_ms() + i)
        } else {
            (i % 2 == 1).then(|| began_ms() - 1_000_000 + i)
        };
        if let Some(at) = finished {
            store.finish(id, Finish::Done, at).await.unwrap();
        }
    }
}

fn seed_events(store: &SqliteTaskStore) {
    let at = |h: u8| UtcDateTime::new(today(), hm(h, 0));
    let events: Vec<Event> = (8..18)
        .map(|h| Event {
            account: "google:personal".to_owned(),
            id: format!("e{h}"),
            calendar: Some("primary".to_owned()),
            title: format!("Meeting {h}"),
            start: at(h),
            end: at(h) + Duration::minutes(45),
            all_day: false,
            url: Some(format!("https://meet.example/{h}")),
            status: Some("confirmed".to_owned()),
            organizer: None,
            attendees: vec![],
        })
        .collect();
    let from = UtcDateTime::new(today(), Time::MIDNIGHT);
    store
        .replace("google:personal", from, from + Duration::days(1), &events)
        .unwrap();
}

/// 1 000 dictations and 200 threads of five turns each.
fn seed_history(dir: &Path) -> SqliteHistory {
    let settings = HistorySettings {
        enabled: true,
        retention: Retention::Unlimited,
        size_limit_bytes: 1024 * 1024 * 1024,
    };
    let mut history = SqliteHistory::open(dir, settings).unwrap();
    let tone: Vec<i16> = (0..240).map(|i| (i * 13 % 800) as i16).collect();
    for i in 0..1_000 {
        let id = history.begin(Some("TextEdit")).unwrap();
        history.append(id, &tone).unwrap();
        let text = format!("Dictation {i}: {}", "word ".repeat(40));
        history.done(id, &text, "heard", Some("en")).unwrap();
    }
    for t in 0..200 {
        let mut thread = None;
        for q in 0..5 {
            let (id, _) = history
                .ask_answered(
                    thread,
                    &format!("Question {t}.{q}"),
                    None,
                    &"An answer of a few sentences. ".repeat(10),
                )
                .unwrap();
            thread = Some(id);
        }
    }
    history
}

fn seed_dictionary(dir: &Path) -> DictionaryStore {
    let mut dictionary = DictionaryStore::open(&dir.join("dictionary.sqlite3")).unwrap();
    for i in 0..50 {
        dictionary
            .note_suggestion(&format!("Word{i}"), &format!("word {i}"), None)
            .unwrap();
    }
    dictionary
}

/// AC-7, R-28, R-32: opening each tab reads the local stores and builds the model; with 10 000
/// tasks (200 of them in today), 1 000 dictations and 200 threads on disk the model stays under
/// 20 ms per tab, and the reads and model together under 50 ms at the median (the tab-switch
/// budget of R-32). The worst case, all 10 000 tasks in today, is the model's own test in
/// `hyperme-core` (tests/sheet.rs). Release builds only;
/// run with `cargo test --release -p hyperme-platform --test sheet_reads -- --nocapture
/// --include-ignored` and record the numbers in the pull request.
#[tokio::test]
#[cfg_attr(debug_assertions, ignore)]
async fn opening_each_tab_reads_the_stores_and_builds_quickly() {
    let dir = temp_dir("open");
    let tasks = SqliteTaskStore::open(&dir.join("hyperme.sqlite3")).unwrap();
    seed_tasks(&tasks).await;
    seed_events(&tasks);
    let history = seed_history(&dir.join("history"));
    let dictionary = seed_dictionary(&dir);

    let at = SheetNow {
        day: Now {
            today: today(),
            day_began_ms: began_ms(),
            rules: DayRules::default(),
            morning_shown_ms: None,
            today_seen_ms: None,
        },
        time: hm(12, 0),
    };
    for tab in Tab::ALL {
        let mut reads_ms = Vec::new();
        let mut model_ms = Vec::new();
        for _ in 0..21 {
            let t = Instant::now();
            let snapshot = tasks.snapshot(today(), began_ms()).await.unwrap();
            let meetings: Vec<Meeting> = sync::meetings_on(&tasks, today(), &Utc)
                .unwrap()
                .into_iter()
                .map(|m| Meeting {
                    title: m.title,
                    start: m.start.time(),
                    end: m.end.time(),
                    account: Some(m.account),
                    link: m.url,
                })
                .collect();
            let suggestions: Vec<SuggestionWait> = dictionary
                .suggestions()
                .unwrap()
                .into_iter()
                .map(|s| SuggestionWait {
                    written: s.written,
                    heard: s.heard,
                    at_ms: 0,
                })
                .collect();
            let thread = history
                .threads(None, 1)
                .unwrap()
                .first()
                .map(|newest| Thread {
                    id: newest.id,
                    turns: history
                        .turns(newest.id)
                        .unwrap()
                        .into_iter()
                        .map(|turn| ChatTurn {
                            question: turn.question,
                            answer: turn.answer,
                            failed: turn.state == TurnState::Failed,
                        })
                        .collect(),
                });
            let dictations: Vec<Dictation> = history
                .page(None, 10)
                .unwrap()
                .into_iter()
                .map(|item| Dictation {
                    id: item.id,
                    started_ms: item.started_ms,
                    failed: item.state == "failed",
                    has_audio: item.has_audio,
                    text: item.text,
                })
                .collect();
            reads_ms.push(t.elapsed().as_secs_f64() * 1000.0);

            let sources = Sources {
                snapshot: &snapshot,
                meetings: &meetings,
                connectors: &[],
                suggestions: &suggestions,
                proposals: 0,
                thread: thread.as_ref(),
                dictations: &dictations,
            };
            let t = Instant::now();
            let view = model(tab, &sources, &at);
            model_ms.push(t.elapsed().as_secs_f64() * 1000.0);
            assert!(view.empty.is_none(), "{tab:?}");
        }
        let stats = |v: &mut Vec<f64>| {
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            (v[v.len() / 2], v[v.len() - 1])
        };
        let (reads_median, reads_max) = stats(&mut reads_ms);
        let (model_median, model_max) = stats(&mut model_ms);
        println!(
            "{tab:?}, 21 runs: reads median {reads_median:.2} ms max {reads_max:.2} ms; \
             model median {model_median:.2} ms max {model_max:.2} ms"
        );
        assert!(model_max < 20.0, "{tab:?}: model {model_max:.2} ms");
        assert!(
            reads_median + model_median < 50.0,
            "{tab:?}: reads {reads_median:.2} ms + model {model_median:.2} ms"
        );
    }
}
