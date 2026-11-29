//! The numbers Insights counts (specs/235-insights): what a dictation adds to the day's totals,
//! and the outcomes a command can end with. Numbers only; no text is kept (R-1).

use time::Date;

/// One local day's totals (R-1), as the history store keeps them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UsageDay {
    pub day: Date,
    pub dictations: u64,
    pub words: u64,
    pub speaking_ms: u64,
    pub replacements: u64,
    pub cleanup_words: u64,
    /// Commands by outcome, in [`CommandOutcome::ALL`] order.
    pub commands: [u64; 6],
    pub questions: u64,
}

/// How a voice command ended (spec 27, R-28), in the order and words of the Commands page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CommandOutcome {
    Done,
    Confirmed,
    Dropped,
    Undone,
    Failed,
    /// The deadline of spec 27, R-20, kept apart from `Failed`.
    TookTooLong,
}

impl CommandOutcome {
    /// Every outcome, in display order: the index is the outcome's place in a day's counts.
    pub const ALL: [CommandOutcome; 6] = [
        CommandOutcome::Done,
        CommandOutcome::Confirmed,
        CommandOutcome::Dropped,
        CommandOutcome::Undone,
        CommandOutcome::Failed,
        CommandOutcome::TookTooLong,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CommandOutcome::Done => "Done",
            CommandOutcome::Confirmed => "Confirmed",
            CommandOutcome::Dropped => "Dropped",
            CommandOutcome::Undone => "Undone",
            CommandOutcome::Failed => "Failed",
            CommandOutcome::TookTooLong => "Took too long",
        }
    }

    /// The outcome's stored name: in the command log, the usage columns (`commands_<name>`) and
    /// the page's data. The one list of names.
    pub fn as_str(self) -> &'static str {
        match self {
            CommandOutcome::Done => "done",
            CommandOutcome::Confirmed => "confirmed",
            CommandOutcome::Dropped => "dropped",
            CommandOutcome::Undone => "undone",
            CommandOutcome::Failed => "failed",
            CommandOutcome::TookTooLong => "took_too_long",
        }
    }

    /// The outcome a stored name gives; `None` for a name this build does not know (a newer
    /// build wrote it), which the page shows as unknown under Needs a look.
    pub fn parse(name: &str) -> Option<CommandOutcome> {
        CommandOutcome::ALL.into_iter().find(|o| o.as_str() == name)
    }

    /// The outcome's place in [`ALL`](Self::ALL).
    pub fn index(self) -> usize {
        self as usize
    }
}

/// Milliseconds of audio in `samples` mono samples at `rate` per second.
pub fn speaking_ms(samples: u64, rate: u32) -> u64 {
    if rate == 0 {
        return 0;
    }
    samples * 1000 / u64::from(rate)
}

/// The longest pair of texts whose words are compared one by one; past it, only the
/// difference in length is counted, so a runaway dictation never costs a quadratic table.
const MAX_CELLS: usize = 4_000_000;

/// Words cleanup changed between the transcript and the pasted text (R-1): words removed, added
/// or replaced, by a word-level edit script. Case and punctuation alone are not a change.
pub fn words_changed(before: &str, after: &str) -> u64 {
    let a = words(before);
    let b = words(after);
    // The common head and tail need no table.
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let (a, b) = (&a[head..], &b[head..]);
    let tail = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (a, b) = (&a[..a.len() - tail], &b[..b.len() - tail]);
    if a.is_empty() || b.is_empty() || a.len().saturating_mul(b.len()) > MAX_CELLS {
        return a.len().max(b.len()) as u64;
    }
    // A replacement counts once: changed = longer - longest common subsequence.
    let mut row = vec![0u32; b.len() + 1];
    for x in a {
        let mut diagonal = 0;
        for (j, y) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = if x == y {
                diagonal + 1
            } else {
                above.max(row[j])
            };
            diagonal = above;
        }
    }
    (a.len().max(b.len()) - row[b.len()] as usize) as u64
}

/// Lower-case words with punctuation stripped; a token of punctuation alone is dropped.
fn words(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric())
                .flat_map(char::to_lowercase)
                .collect::<String>()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

/// The typing speed time saved is counted against (spec 98, R-7; spec 235, R-10).
pub const TYPING_WPM: u64 = 40;

/// Seconds `words` would take to type at [`TYPING_WPM`], less the time spent speaking them;
/// never below zero (R-10). The Home page's number and Insights' both come from here.
pub fn seconds_saved(words: u64, speaking_ms: u64) -> i64 {
    let typing_ms = words * 60_000 / TYPING_WPM;
    (typing_ms.saturating_sub(speaking_ms) / 1000) as i64
}

/// Words a window must hold before a speaking speed is shown (R-11).
pub const SPEED_MIN_WORDS: u64 = 200;

/// Days the speaking speed and the top apps look back over, today included (R-8, R-11).
pub const WINDOW_DAYS: i64 = 30;

/// Words per minute of speaking, rounded; `None` under [`SPEED_MIN_WORDS`] or with no speaking
/// time (R-11).
pub fn speaking_speed(words: u64, speaking_ms: u64) -> Option<u32> {
    if words < SPEED_MIN_WORDS || speaking_ms == 0 {
        return None;
    }
    let wpm = (words * 60_000 + speaking_ms / 2) / speaking_ms;
    u32::try_from(wpm).ok()
}

/// The current and longest streaks, in days (R-9).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Streaks {
    pub current: u32,
    pub longest: u32,
}

/// A day with a finished dictation or command keeps a streak (R-9).
fn active(day: &UsageDay) -> bool {
    day.dictations > 0 || day.commands.iter().any(|&c| c > 0)
}

/// Consecutive local days with activity. The current streak ends today or yesterday; any day
/// without activity breaks a run (R-9). `days` may come in any order.
pub fn streaks(days: &[UsageDay], today: Date) -> Streaks {
    let mut on: Vec<Date> = days.iter().filter(|d| active(d)).map(|d| d.day).collect();
    on.sort_unstable();
    on.dedup();
    let mut longest = 0;
    let mut run = 0;
    let mut last: Option<Date> = None;
    for &day in &on {
        run = match last {
            Some(prev) if prev.next_day() == Some(day) => run + 1,
            _ => 1,
        };
        longest = longest.max(run);
        last = Some(day);
    }
    let current = match last {
        Some(end) if end == today || end.next_day() == Some(today) => run,
        _ => 0,
    };
    Streaks { current, longest }
}

/// Weeks the activity grid shows a page (R-8).
pub const GRID_WEEKS: usize = 26;

/// The words and time saved of this week as the Home page counts them, from the history
/// (spec 98, R-7), passed through so both pages agree (R-10).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HistoryWeek {
    pub words: u64,
    pub seconds_saved: i64,
}

/// One day's words per app, most first, for the grid's top app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayApps {
    pub day: Date,
    pub apps: Vec<(String, u64)>,
}

/// One cell of the activity grid (R-8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridDay {
    pub day: Date,
    pub words: u64,
    pub commands: u64,
    pub top_app: Option<String>,
}

/// Every number on the Insights page (R-8, R-15).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Insights {
    pub words_week: u64,
    pub words_all: u64,
    pub seconds_saved_week: i64,
    pub seconds_saved_all: i64,
    /// Over the last [`WINDOW_DAYS`]; `None` under [`SPEED_MIN_WORDS`].
    pub speaking_speed: Option<u32>,
    pub streak: Streaks,
    /// [`GRID_WEEKS`] weeks, Monday first, oldest first.
    pub grid: Vec<GridDay>,
    /// Totals reach back before this page of the grid.
    pub earlier: bool,
    /// By outcome, in [`CommandOutcome::ALL`] order.
    pub commands_week: [u64; 6],
    pub commands_all: [u64; 6],
    pub questions_week: u64,
    pub questions_all: u64,
    pub tasks_week: u64,
    pub tasks_all: u64,
    pub replacements_week: u64,
    pub cleanup_words_week: u64,
    /// Five apps by words over the last [`WINDOW_DAYS`], most first.
    pub top_apps: Vec<(String, u64)>,
}

/// The Monday that starts `day`'s week.
pub fn week_start(day: Date) -> Date {
    day - time::Duration::days(i64::from(day.weekday().number_days_from_monday()))
}

/// The first and last day of grid page `page`: 0 ends with this week, 1 the 26 weeks before.
/// A page past the earliest date `time` holds (the page sends any `u32`) gives that earliest
/// page instead of a panic.
pub fn grid_range(today: Date, page: u32) -> (Date, Date) {
    let weeks = GRID_WEEKS as i64;
    let span = time::Duration::days(weeks * 7 - 1);
    let range = (week_start(today) + time::Duration::days(6))
        .checked_sub(time::Duration::weeks(weeks * i64::from(page)))
        .and_then(|end| Some((end.checked_sub(span)?, end)));
    range.unwrap_or_else(|| {
        let start = week_start(Date::MIN + time::Duration::weeks(1));
        (start, start + span)
    })
}

/// The first day of the speaking speed and top apps window.
pub fn window_start(today: Date) -> Date {
    today - time::Duration::days(WINDOW_DAYS - 1)
}

/// Computes the page from the daily totals (R-15): `days` in any order, `apps` the top apps of
/// the window, `day_apps` the grid page's words per app, `tasks` done (this week, all time).
pub fn insights(
    days: &[UsageDay],
    today: Date,
    page: u32,
    week: HistoryWeek,
    mut apps: Vec<(String, u64)>,
    day_apps: &[DayApps],
    tasks: (u64, u64),
) -> Insights {
    let monday = week_start(today);
    let window = window_start(today);
    let (grid_from, grid_to) = grid_range(today, page);
    let mut out = Insights {
        words_week: week.words,
        words_all: 0,
        seconds_saved_week: week.seconds_saved,
        seconds_saved_all: 0,
        speaking_speed: None,
        streak: streaks(days, today),
        grid: Vec::with_capacity(GRID_WEEKS * 7),
        earlier: false,
        commands_week: [0; 6],
        commands_all: [0; 6],
        questions_week: 0,
        questions_all: 0,
        tasks_week: tasks.0,
        tasks_all: tasks.1,
        replacements_week: 0,
        cleanup_words_week: 0,
        top_apps: Vec::new(),
    };
    let (mut window_words, mut window_ms) = (0, 0);
    for d in days {
        out.words_all += d.words;
        out.seconds_saved_all += seconds_saved(d.words, d.speaking_ms);
        out.questions_all += d.questions;
        for (all, c) in out.commands_all.iter_mut().zip(d.commands) {
            *all += c;
        }
        if d.day >= monday && d.day <= today {
            out.questions_week += d.questions;
            out.replacements_week += d.replacements;
            out.cleanup_words_week += d.cleanup_words;
            for (week, c) in out.commands_week.iter_mut().zip(d.commands) {
                *week += c;
            }
        }
        if d.day >= window && d.day <= today {
            window_words += d.words;
            window_ms += d.speaking_ms;
        }
        if d.day < grid_from {
            out.earlier = true;
        }
    }
    out.speaking_speed = speaking_speed(window_words, window_ms);
    let mut day = grid_from;
    while day <= grid_to {
        let totals = days.iter().find(|d| d.day == day);
        let top_app = day_apps
            .iter()
            .find(|a| a.day == day)
            .and_then(|a| {
                a.apps
                    .iter()
                    .max_by_key(|(name, w)| (*w, std::cmp::Reverse(name.clone())))
            })
            .map(|(name, _)| name.clone());
        out.grid.push(GridDay {
            day,
            words: totals.map_or(0, |d| d.words),
            commands: totals.map_or(0, |d| d.commands.iter().sum()),
            top_app,
        });
        match day.next_day() {
            Some(next) => day = next,
            None => break,
        }
    }
    apps.truncate(5);
    out.top_apps = apps;
    out
}
