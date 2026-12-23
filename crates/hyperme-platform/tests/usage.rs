//! Spec 235 slice 1: the daily usage totals in the history store. Tests cite the spec's
//! requirements and acceptance criteria. Every store lives in a fresh folder under the target
//! directory, on a manual clock and a fixed time zone.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use hyperme_core::config::Retention;
use hyperme_core::schedule::Zone;
use hyperme_core::traits::{EditRecord, History};
use hyperme_core::usage::CommandOutcome;
use hyperme_platform::history::{
    ChatSettings, DictationUsage, HistorySettings, SqliteHistory, UsageDay,
};
use time::{Date, Month, UtcDateTime, UtcOffset};

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const HOUR_MS: i64 = 60 * 60 * 1000;

fn temp_dir(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("usage")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn tone(ms: usize) -> Vec<i16> {
    (0..ms * 24)
        .map(|i| ((i as f32 * 0.05).sin() * 8000.0) as i16)
        .collect()
}

fn settings(enabled: bool, retention: Retention) -> HistorySettings {
    HistorySettings {
        enabled,
        retention,
        size_limit_bytes: 1024 * 1024 * 1024,
    }
}

/// One hour east of UTC, as Madrid in winter.
struct Plus1;

impl Zone for Plus1 {
    fn offset_at(&self, _: UtcDateTime) -> UtcOffset {
        UtcOffset::from_hms(1, 0, 0).unwrap()
    }
}

/// 1 January 2026, 12:00 UTC.
const START_MS: i64 = 1_767_268_800_000;

fn open_store(dir: &Path, settings: HistorySettings) -> (SqliteHistory, Arc<AtomicI64>) {
    let clock = Arc::new(AtomicI64::new(START_MS));
    let now = clock.clone();
    let mut store = SqliteHistory::open_with_clock(
        dir,
        settings,
        ChatSettings {
            keep: true,
            retention: Retention::Unlimited,
        },
        move || now.load(Ordering::SeqCst),
    )
    .unwrap();
    store.set_usage_zone(Box::new(Plus1));
    (store, clock)
}

fn date(month: Month, day: u8) -> Date {
    Date::from_calendar_date(2026, month, day).unwrap()
}

fn usage(words: u64, app: Option<&str>) -> DictationUsage<'_> {
    DictationUsage {
        words,
        speaking_ms: words * 400,
        replacements: 1,
        cleanup_words: 2,
        app,
    }
}

/// Every value in the usage tables, as text, for the privacy check.
fn usage_dump(store: &SqliteHistory) -> String {
    let days = store.usage_days().unwrap();
    let apps = store
        .usage_apps(date(Month::January, 1), date(Month::December, 31))
        .unwrap();
    format!("{days:?} {apps:?}")
}

fn dictate(store: &mut SqliteHistory, text: &str, ms: usize, app: &str) {
    let id = store.begin(Some(app)).unwrap();
    for frame in tone(ms).chunks(480) {
        store.append(id, frame).unwrap();
    }
    store.done(id, text, "heard words", Some("en")).unwrap();
}

/// AC-1 (R-1): a dictation, a command and a question each add the right counts to today's row;
/// the row holds numbers and app names only, never the fixture's text.
#[test]
fn a_dictation_a_command_and_a_question_add_to_today() {
    let dir = temp_dir("today");
    let (mut store, _) = open_store(&dir, settings(true, Retention::Days(30)));
    dictate(&mut store, "Secret plan for the launch", 2000, "Mail");
    store
        .record_dictation(&usage(5, Some("Mail")))
        .expect("recorded");
    store.record_dictation(&usage(3, Some("Slack"))).unwrap();
    store.record_command(CommandOutcome::Done).unwrap();
    store.record_command(CommandOutcome::TookTooLong).unwrap();
    store
        .ask_answered(None, "What is the hidden agenda?", None, "Nothing.")
        .unwrap();

    let days = store.usage_days().unwrap();
    assert_eq!(days.len(), 1);
    let today = &days[0];
    assert_eq!(today.day, date(Month::January, 1));
    assert_eq!(today.dictations, 2);
    assert_eq!(today.words, 8);
    assert_eq!(today.speaking_ms, 8 * 400);
    assert_eq!(today.replacements, 2);
    assert_eq!(today.cleanup_words, 4);
    assert_eq!(today.commands, [1, 0, 0, 0, 0, 1]);
    assert_eq!(today.questions, 1);
    assert_eq!(
        store
            .usage_apps(date(Month::January, 1), date(Month::January, 1))
            .unwrap(),
        [("Mail".to_owned(), 5), ("Slack".to_owned(), 3)]
    );

    let dump = usage_dump(&store);
    for secret in ["Secret", "launch", "hidden", "agenda", "Nothing", "heard"] {
        assert!(!dump.contains(secret), "{secret} leaked into usage: {dump}");
    }
}

/// R-1: the local day decides the row. 23:30 UTC is already the next day one hour east.
#[test]
fn the_row_is_the_local_day() {
    let dir = temp_dir("local-day");
    let (mut store, clock) = open_store(&dir, settings(true, Retention::Days(30)));
    clock.store(START_MS + 11 * HOUR_MS + 30 * 60_000, Ordering::SeqCst);
    store.record_dictation(&usage(4, None)).unwrap();
    let days: Vec<Date> = store.usage_days().unwrap().iter().map(|d| d.day).collect();
    assert_eq!(days, [date(Month::January, 2)]);
    // A dictation with no app adds words but no app row.
    assert!(
        store
            .usage_apps(date(Month::January, 1), date(Month::January, 3))
            .unwrap()
            .is_empty()
    );
}

/// AC-3 (R-3): after retention removes 40-day-old items, the daily totals are unchanged;
/// Reset stats and Clear history empty them.
#[test]
fn totals_outlive_retention_and_reset_empties_them() {
    let dir = temp_dir("retention");
    let (mut store, clock) = open_store(&dir, settings(true, Retention::Days(30)));
    for day in 0..3 {
        clock.store(START_MS + day * DAY_MS, Ordering::SeqCst);
        dictate(&mut store, "one two three", 500, "Notes");
        store.record_dictation(&usage(3, Some("Notes"))).unwrap();
    }
    let before = store.usage_days().unwrap();
    clock.store(START_MS + 42 * DAY_MS, Ordering::SeqCst);
    store.cleanup().unwrap();
    assert!(store.items().unwrap().is_empty(), "retention ran");
    assert_eq!(store.usage_days().unwrap(), before);

    store.reset_usage().unwrap();
    assert!(store.usage_days().unwrap().is_empty());
    assert!(
        store
            .usage_apps(date(Month::January, 1), date(Month::December, 31))
            .unwrap()
            .is_empty()
    );

    store.record_dictation(&usage(3, Some("Notes"))).unwrap();
    dictate(&mut store, "kept until cleared", 500, "Notes");
    store.clear_history().unwrap();
    assert!(store.usage_days().unwrap().is_empty());
    assert!(store.items().unwrap().is_empty());
}

/// AC-4 (R-4): with history off the totals still fill; with Keep usage stats off nothing is
/// written.
#[test]
fn history_off_still_counts_unless_keep_usage_is_off() {
    let dir = temp_dir("off");
    let (mut store, _) = open_store(&dir, settings(false, Retention::Days(30)));
    store.record_dictation(&usage(6, Some("Mail"))).unwrap();
    store.record_command(CommandOutcome::Failed).unwrap();
    assert_eq!(store.usage_days().unwrap()[0].words, 6);

    let dir = temp_dir("keep-off");
    let (mut store, _) = open_store(&dir, settings(false, Retention::Days(30)));
    store.set_keep_usage(false);
    store.record_dictation(&usage(6, Some("Mail"))).unwrap();
    store.record_command(CommandOutcome::Done).unwrap();
    store
        .ask_answered(None, "A question", None, "An answer")
        .unwrap();
    assert!(store.usage_days().unwrap().is_empty());
    assert!(!store.fill_usage().unwrap(), "nothing filled while off");
    assert!(store.usage_days().unwrap().is_empty());
}

/// AC-5 (R-5): on a history of 20 days and no totals, the first run fills 20 rows that match a
/// hand count: dictations, words and speaking time of done dictations (not edits or failures),
/// words per app and questions from Chat; fixes start at zero. It fills once.
#[test]
fn the_first_run_fills_the_totals_from_history() {
    let dir = temp_dir("fill");
    let (mut store, clock) = open_store(&dir, settings(true, Retention::Days(30)));
    // The history as it stood before totals were kept: nothing counted live.
    store.set_keep_usage(false);
    for day in 0..20 {
        clock.store(START_MS + day * DAY_MS, Ordering::SeqCst);
        // Day n has n % 3 + 1 dictations of two words and 1 s each, into Mail.
        for _ in 0..(day % 3 + 1) {
            dictate(&mut store, "hello there", 1000, "Mail");
        }
        if day % 5 == 0 {
            dictate(&mut store, "one two three four", 500, "Slack");
            store
                .ask_answered(None, "How long?", None, "Long.")
                .unwrap();
        }
    }
    // Neither a failed dictation nor a voice edit counts.
    let failed = store.begin(Some("Mail")).unwrap();
    store.failed(failed, "no network").unwrap();
    let edit = store.begin(Some("Mail")).unwrap();
    store
        .edited(
            edit,
            &EditRecord {
                instruction: "shorter",
                original: "a long text here",
                result: "short text",
                transcript: "make it shorter",
                language: Some("en"),
            },
        )
        .unwrap();

    assert!(store.usage_days().unwrap().is_empty(), "nothing yet");
    store.set_keep_usage(true);
    assert!(store.fill_usage().unwrap());
    let days = store.usage_days().unwrap();
    assert_eq!(days.len(), 20);
    for (n, day) in days.iter().enumerate() {
        let n = n as u64;
        let mail = n % 3 + 1;
        let slack = u64::from(n.is_multiple_of(5));
        let want = UsageDay {
            day: date(Month::January, 1) + time::Duration::days(n as i64),
            dictations: mail + slack,
            words: mail * 2 + slack * 4,
            speaking_ms: mail * 1000 + slack * 500,
            replacements: 0,
            cleanup_words: 0,
            commands: [0; 6],
            questions: slack,
        };
        assert_eq!(day, &want, "day {n}");
    }
    let apps = store
        .usage_apps(date(Month::January, 1), date(Month::January, 20))
        .unwrap();
    let mail_words: u64 = (0..20u64).map(|n| (n % 3 + 1) * 2).sum();
    assert_eq!(
        apps,
        [("Mail".to_owned(), mail_words), ("Slack".to_owned(), 16)]
    );

    // Once only: a second run, and a reopened store, change nothing.
    assert!(!store.fill_usage().unwrap());
    drop(store);
    let (mut store, _) = open_store(&dir, settings(true, Retention::Days(30)));
    assert!(!store.fill_usage().unwrap());
    assert_eq!(store.usage_days().unwrap(), days);
}

/// R-3: Reset stats does not bring the history back into the totals on the next run.
#[test]
fn reset_stats_does_not_refill() {
    let dir = temp_dir("no-refill");
    let (mut store, _) = open_store(&dir, settings(true, Retention::Days(30)));
    dictate(&mut store, "hello there", 1000, "Mail");
    assert!(store.fill_usage().unwrap());
    store.reset_usage().unwrap();
    drop(store);
    let (mut store, _) = open_store(&dir, settings(true, Retention::Days(30)));
    assert!(!store.fill_usage().unwrap());
    assert!(store.usage_days().unwrap().is_empty());
}

/// AC-6 (R-10): the week's time saved on Insights is the Home page's number for the same week.
#[test]
fn insights_time_saved_equals_the_home_page() {
    let dir = temp_dir("home-equal");
    let (mut store, clock) = open_store(&dir, settings(true, Retention::Days(30)));
    for n in 0..4 {
        clock.store(START_MS + n * HOUR_MS, Ordering::SeqCst);
        dictate(&mut store, &"word ".repeat(120), 3000, "Mail");
        store.record_dictation(&usage(120, Some("Mail"))).unwrap();
    }
    let now = clock.load(Ordering::SeqCst);
    let home = store.stats(now, 60).unwrap();
    let page = store.insights(0, now, (1, 4)).unwrap();
    assert!(home.seconds_saved > 0);
    assert_eq!(page.seconds_saved_week, home.seconds_saved);
    assert_eq!(page.words_week, home.words_this_week);
    assert_eq!(page.words_all, 480);
    assert_eq!((page.tasks_week, page.tasks_all), (1, 4));
    assert_eq!(page.top_apps, [("Mail".to_owned(), 480)]);
    let today = page
        .grid
        .iter()
        .find(|c| c.day == date(Month::January, 1))
        .unwrap();
    assert_eq!(today.top_app.as_deref(), Some("Mail"));
}

/// AC-9 (R-15, R-17): with three years of totals (1 100 days, a few apps each), `insights`
/// returns in under 20 ms; a guard on CI's machine, measured live on the owner's Mac.
#[test]
fn insights_over_three_years_is_fast() {
    let dir = temp_dir("three-years");
    let (mut store, clock) = open_store(&dir, settings(true, Retention::Unlimited));
    let apps = ["Mail", "Slack", "Notes", "Safari", "Terminal", "Xcode"];
    for n in 0..1100i64 {
        clock.store(START_MS + n * DAY_MS, Ordering::SeqCst);
        for app in apps.iter().cycle().skip(n as usize % 6).take(3) {
            store.record_dictation(&usage(40, Some(app))).unwrap();
        }
        store.record_command(CommandOutcome::Done).unwrap();
    }
    assert_eq!(store.usage_days().unwrap().len(), 1100);
    // A large history beside the totals: 10 000 dictations, the last 2 000 this week, which
    // `stats` scans for the week's words and time saved. Written straight into the index, as
    // the history's own speed checks do, so the fixture costs milliseconds.
    let end = clock.load(Ordering::SeqCst);
    drop(store);
    {
        let db = rusqlite::Connection::open(dir.join("history.sqlite3")).unwrap();
        db.execute_batch("BEGIN").unwrap();
        for i in 0..10_000i64 {
            let at = if i < 8_000 {
                end - 1_000 * DAY_MS + i * HOUR_MS
            } else {
                end - 2 * DAY_MS + (i - 8_000) * 60_000
            };
            db.execute(
                "INSERT INTO dictations (started_ms, finished_ms, app, language, text, state,
                 audio_bytes) VALUES (?1, ?1, 'Mail', 'en', 'one two three four five', 'done', 0)",
                rusqlite::params![at],
            )
            .unwrap();
        }
        db.execute_batch("COMMIT").unwrap();
    }
    let (store, _) = open_store(&dir, settings(true, Retention::Unlimited));
    let now = end;
    // The best of five, so one slow tick on a shared runner does not fail the guard.
    let mut best = std::time::Duration::MAX;
    let mut page = None;
    for _ in 0..5 {
        let started = std::time::Instant::now();
        page = Some(store.insights(0, now, (0, 0)).unwrap());
        best = best.min(started.elapsed());
    }
    let page = page.unwrap();
    assert_eq!(page.words_week, 2_000 * 5, "the week came from the history");
    assert_eq!(page.words_all, 1100 * 120);
    assert_eq!(page.streak.longest, 1100);
    assert!(page.earlier);
    eprintln!("insights over 1100 days and 10 000 dictations: {best:?}");
    assert!(best.as_millis() < 20, "insights took {best:?}");
}

/// R-2 (amended): the write that holds the history store is one small transaction. Measured
/// on a real file over 200 dictations; the guard is loose for CI's shared machines.
#[test]
fn recording_a_dictation_is_a_short_write() {
    let dir = temp_dir("write-cost");
    let (mut store, _) = open_store(&dir, settings(true, Retention::Days(30)));
    let mut times = Vec::new();
    for _ in 0..200 {
        let started = std::time::Instant::now();
        store.record_dictation(&usage(40, Some("Mail"))).unwrap();
        times.push(started.elapsed());
    }
    times.sort();
    let (median, p99, max) = (times[100], times[198], times[199]);
    eprintln!("record_dictation: median {median:?}, p99 {p99:?}, max {max:?}");
    assert!(median.as_millis() < 20, "median {median:?}");
}

/// Madrid: one hour east of UTC in winter, two in summer; summer time ends on Sunday 25
/// October 2026 at 01:00 UTC.
struct Madrid;

impl Zone for Madrid {
    fn offset_at(&self, at: UtcDateTime) -> UtcOffset {
        let change = UtcDateTime::from_unix_timestamp(1_792_890_000).unwrap();
        UtcOffset::from_hms(if at < change { 2 } else { 1 }, 0, 0).unwrap()
    }
}

/// AC-6 (R-8, R-10), review of PR 337: one week boundary for every number on the page, from the
/// Mac's zone, even when summer time ends inside the week. Monday 19 October 2026 began at
/// 22:00 UTC on the 18th (summer time); a dictation at 22:30 UTC that Sunday belongs to the
/// week, in the history's words as in the daily totals.
#[test]
fn one_week_boundary_across_a_dst_change() {
    let dir = temp_dir("dst-week");
    let clock = Arc::new(AtomicI64::new(0));
    let now = clock.clone();
    let mut store = SqliteHistory::open_with_clock(
        &dir,
        settings(true, Retention::Days(30)),
        ChatSettings {
            keep: true,
            retention: Retention::Unlimited,
        },
        move || now.load(Ordering::SeqCst),
    )
    .unwrap();
    store.set_usage_zone(Box::new(Madrid));
    // 18 October 2026 22:30 UTC: Monday 19 October 00:30 in Madrid.
    let monday_early = 1_792_362_600_000;
    // 18 October 2026 21:30 UTC: still Sunday 18 October in Madrid, the week before.
    let sunday_late = monday_early - HOUR_MS;
    for (at, words) in [(sunday_late, 7u64), (monday_early, 3)] {
        clock.store(at, Ordering::SeqCst);
        dictate(&mut store, &"word ".repeat(words as usize), 1000, "Mail");
        store.record_dictation(&usage(words, Some("Mail"))).unwrap();
        store.record_command(CommandOutcome::Done).unwrap();
    }
    // Sunday 25 October 2026 12:00 UTC, after the change: the week of the 19th.
    let sunday = 1_792_929_600_000;
    clock.store(sunday, Ordering::SeqCst);
    let page = store.insights(0, sunday, (0, 0)).unwrap();
    assert_eq!(
        page.words_week, 3,
        "Monday 00:30 counts, Sunday 23:30 does not"
    );
    assert_eq!(page.commands_week, [1, 0, 0, 0, 0, 0]);
    let usage_week: u64 = store
        .usage_days()
        .unwrap()
        .iter()
        .filter(|d| d.day >= date(Month::October, 19))
        .map(|d| d.words)
        .sum();
    assert_eq!(page.words_week, usage_week);
}
