//! The budget report (specs/671-test-rig, slice 2; spec section 7.4, design section 4): reads a
//! trace store through a reader that cannot write ([`TraceReader`]) and says, per day and for the
//! window, whether the speed budgets held.
//!
//! Numbers only (AC-15): what is read from a trace is turned at once into [`Facts`], which hold
//! numbers and fixed words and nothing else, and every line printed is built from those and from
//! this file's own words. No name, label or field value of the store is ever printed.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use hyperme_core::trace::{
    ANSWER, CAPTURE, DICTATION, FIRST_TOKEN, INSERT, MIC_START, QUESTION, SCHEMA,
};
use hyperme_platform::trace_store::{StoredTrace, TraceReader, percentile};
use serde_json::{Map, Value, json};

const USAGE: &str = "\
usage:
  hyperme-quality budgets --db FILE [--days 7] [--utc-offset +0100] [--require MEASURE]...
                          [--idle-memory-kib N --idle-cpu-percent F] [--no-counts]
                          [--out FILE] [--json FILE] [--now-ms N]
  hyperme-quality budgets --db FILE --since-ms N --each MEASURE [--now-ms N]
  hyperme-quality budgets --check FILE [--max-age-hours 36] [--now-ms N]

Reads the trace store read-only and prints the speed budgets of spec 671 section 7.4 for the
whole days before today (--days of them), per day and for the window, as numbers only.
MEASURE is key_down, release_to_text, release_to_card, first_word or release_to_replaced.
--require makes \"too few\" for that measure fail. --no-counts leaves out how many dictations
there were (the table that may be published). --each prints one line per row since a moment.
--check reads a result written by --json: green, red, no data, or older than 36 hours.

Exit: 0 green, 1 red, 2 could not read (or a wrong option), 3 no data.";

const DAY_MS: i64 = 24 * 60 * 60 * 1000;
/// The Julian day of 1970-01-01.
const UNIX_JULIAN_DAY: i64 = 2_440_588;
/// A spoken question's dictation ends at most this long before the question starts
/// (`scripts/measure-questions.sh`).
const QUESTION_GAP_MS: i64 = 30_000;
/// Over 150 ms: the share key-down's threshold counts.
const SLOW_KEY_DOWN_US: u64 = 150_000;
/// A day "counts" (spec AC-11) with at least this many dictations.
const ENOUGH_DICTATIONS: usize = 20;

/// The measures of spec section 7.4 read from traces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    KeyDown,
    ReleaseToText,
    ReleaseToCard,
    FirstWord,
    ReleaseToReplaced,
}

impl Measure {
    pub const ALL: [Measure; 5] = [
        Measure::KeyDown,
        Measure::ReleaseToText,
        Measure::ReleaseToCard,
        Measure::FirstWord,
        Measure::ReleaseToReplaced,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Measure::KeyDown => "key_down",
            Measure::ReleaseToText => "release_to_text",
            Measure::ReleaseToCard => "release_to_card",
            Measure::FirstWord => "first_word",
            Measure::ReleaseToReplaced => "release_to_replaced",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Measure::KeyDown => "Key-down to recording",
            Measure::ReleaseToText => "Key release to cleaned text",
            Measure::ReleaseToCard => "Release to command card",
            Measure::FirstWord => "Release to an answer's first word",
            Measure::ReleaseToReplaced => "Release to replaced, voice edits",
        }
    }

    fn parse(id: &str) -> Option<Measure> {
        Measure::ALL.into_iter().find(|m| m.id() == id)
    }

    fn rule(self) -> &'static Rule {
        RULES
            .iter()
            .find(|r| r.measure == self)
            .expect("every measure has a rule")
    }
}

/// One measure's threshold for red (design section 4.3): data, with where it comes from.
#[derive(Debug)]
pub struct Rule {
    pub measure: Measure,
    /// Below this many rows the measure is "too few", not red.
    pub min_count: usize,
    pub median_over_ms: Option<u64>,
    pub p90_over_ms: Option<u64>,
    /// Red when more than this share of rows is over 150 ms (key-down only).
    pub share_over_150_pct: Option<f64>,
    /// The spec and criterion of the budget.
    pub budget: &'static str,
    /// The results file the value was agreed from (spec R-22, AC-11).
    pub justified_by: Option<&'static str>,
}

/// Whether the thresholds below were agreed from the owner's own days (spec R-22, AC-11).
pub const THRESHOLDS_AGREED: bool = true;

/// The owner's last 30 days, read once on 10 December 2026 (spec 671 slice 2, step 3).
const OWNERS_30_DAYS: &str = "docs/results/2026-12-10-budgets-30-days.md";

/// The thresholds, agreed from the owner's last 30 days (`OWNERS_30_DAYS`; why each value, and
/// the days red under them, in `docs/BUDGETS.md`, "The thresholds, agreed from this table"). A
/// threshold is what the product should hold, not a line drawn above the worst day: where the
/// days miss it they stay red. They are spec section 7.4's starting values, each kept after
/// reading the table:
/// - key-down: the built-in microphone's known miss (about 70 ms here) sits under the median
///   line on a normal day (medians 68 to 76 ms); the 5% share over 150 ms separates the days that
///   look like that microphone alone (0.0% and 3.7%) from the days mixed with the slow starts
///   (6.7% to 72.4%). Red on 8 of the 10 days that counted.
/// - release to text: the product's budget (median under 800 ms) and spec 25 AC-10's 90th
///   percentile; every counted day held them (medians 458 to 740 ms, 90th at most 1127 ms).
/// - card: spec 27 AC-15's values, kept until the owner says what fast enough is for a card;
///   the days miss them (window median 1585 ms, 90th 2532 ms).
/// - first word and voice edits: too few to judge; the spec's values stay.
pub const RULES: [Rule; 5] = [
    Rule {
        measure: Measure::KeyDown,
        min_count: 20,
        median_over_ms: Some(100),
        p90_over_ms: None,
        share_over_150_pct: Some(5.0),
        budget: "CLAUDE.md, under 50 ms to the first sample; spec 25 AC-2",
        justified_by: Some(OWNERS_30_DAYS),
    },
    Rule {
        measure: Measure::ReleaseToText,
        min_count: 20,
        median_over_ms: Some(800),
        p90_over_ms: Some(1200),
        share_over_150_pct: None,
        budget: "CLAUDE.md, under 800 ms; spec 25 AC-10",
        justified_by: Some(OWNERS_30_DAYS),
    },
    Rule {
        measure: Measure::ReleaseToCard,
        min_count: 10,
        median_over_ms: Some(1000),
        p90_over_ms: Some(1500),
        share_over_150_pct: None,
        budget: "spec 27 AC-15",
        justified_by: Some(OWNERS_30_DAYS),
    },
    Rule {
        measure: Measure::FirstWord,
        min_count: 10,
        median_over_ms: Some(1500),
        p90_over_ms: None,
        share_over_150_pct: None,
        budget: "spec 271 AC-13",
        justified_by: Some(OWNERS_30_DAYS),
    },
    Rule {
        measure: Measure::ReleaseToReplaced,
        min_count: 10,
        median_over_ms: Some(1000),
        p90_over_ms: Some(1500),
        share_over_150_pct: None,
        budget: "spec 151 AC-17",
        justified_by: Some(OWNERS_30_DAYS),
    },
];

/// Idle memory of all processes, red over this (CLAUDE.md, under 100 MB).
const IDLE_MEMORY_MB: f64 = 100.0;
/// Idle processor time over 60 s, red over this (spec 25 AC-19).
const IDLE_CPU_PCT: f64 = 0.5;

/// A trace's outcome, as one of the engine's fixed words; anything else is "other".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Pasted,
    Copied,
    Acted,
    Answered,
    Failed,
    Cancelled,
    NothingHeard,
    Other,
}

impl Outcome {
    const ALL: [Outcome; 8] = [
        Outcome::Pasted,
        Outcome::Copied,
        Outcome::Acted,
        Outcome::Answered,
        Outcome::Failed,
        Outcome::Cancelled,
        Outcome::NothingHeard,
        Outcome::Other,
    ];

    fn of(text: &str) -> Outcome {
        match text {
            "pasted" => Outcome::Pasted,
            "copied" => Outcome::Copied,
            "acted" => Outcome::Acted,
            "answered" => Outcome::Answered,
            "failed" => Outcome::Failed,
            "cancelled" => Outcome::Cancelled,
            "nothing_heard" => Outcome::NothingHeard,
            _ => Outcome::Other,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Outcome::Pasted => "pasted",
            Outcome::Copied => "copied",
            Outcome::Acted => "acted",
            Outcome::Answered => "answered",
            Outcome::Failed => "failed",
            Outcome::Cancelled => "cancelled",
            Outcome::NothingHeard => "nothing_heard",
            Outcome::Other => "other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Dictation,
    Question,
    /// A root span core declares, that no measure reads (a command, a draft).
    Other,
    /// A root span core does not declare: a renamed span, which must not read as a quiet day.
    Unknown,
}

/// The fields the measures read, each named as core's schema declares it under its span. A test
/// holds them to the schema, so a rename in core fails it instead of emptying a measure.
const NO_AUDIO: (&str, &str) = (MIC_START, "no_audio");
const EDIT_READ: (&str, &str) = (DICTATION, "edit_read");

/// How many traces of unknown root name in the window make the report red: the dictation minimum.
const UNKNOWN_ROOTS_RED: usize = 20;

/// What the report keeps of one trace: numbers and fixed words, nothing else (AC-15).
#[derive(Debug, Clone, Copy)]
struct Facts {
    kind: Kind,
    outcome: Outcome,
    started_ms: i64,
    duration_us: u64,
    key_down_us: Option<u64>,
    no_audio: bool,
    release_us: Option<u64>,
    insert_start_us: Option<u64>,
    insert_end_us: Option<u64>,
    edit: bool,
    first_token_us: Option<u64>,
}

impl Facts {
    fn of(trace: &StoredTrace) -> Facts {
        let root = trace.spans.first();
        let span = |name: &str| trace.spans.iter().skip(1).find(|s| s.name == name);
        let kind = match root.map(|r| r.name.as_str()) {
            Some(DICTATION) => Kind::Dictation,
            Some(QUESTION) => Kind::Question,
            Some(name) if SCHEMA.iter().any(|(declared, _)| *declared == name) => Kind::Other,
            _ => Kind::Unknown,
        };
        let mic = span(MIC_START);
        let insert = span(INSERT);
        Facts {
            kind,
            outcome: Outcome::of(&trace.outcome),
            started_ms: trace.started_ms,
            duration_us: root.map_or(0, |r| r.duration_us),
            key_down_us: mic.map(|s| s.duration_us),
            no_audio: mic
                .and_then(|s| s.fields.get(NO_AUDIO.1))
                .and_then(Value::as_bool)
                == Some(true),
            release_us: span(CAPTURE).map(|s| s.start_us + s.duration_us),
            insert_start_us: insert.map(|s| s.start_us),
            insert_end_us: insert.map(|s| s.start_us + s.duration_us),
            edit: root
                .and_then(|r| r.fields.get(EDIT_READ.1))
                .is_some_and(|v| !v.is_null()),
            first_token_us: span(ANSWER)
                .and_then(|s| s.events.get(FIRST_TOKEN))
                .and_then(Value::as_u64),
        }
    }

    fn dictation(&self) -> bool {
        self.kind == Kind::Dictation
    }

    fn released_ms(&self) -> Option<i64> {
        self.release_us.map(|r| self.started_ms + (r / 1000) as i64)
    }
}

/// One row of a measure: its value, and the moment it is filed under.
#[derive(Debug, Clone, Copy)]
struct Row {
    at_ms: i64,
    value_us: u64,
    no_audio: bool,
    /// For a question: its outcome, for `--each`.
    outcome: Outcome,
}

/// The rows of `measure` among `facts` started in `[from, to)`, and how many traces could have
/// given one (for "not measured"). `all` is every trace read, for a question's dictation.
fn rows(measure: Measure, facts: &[Facts], all: &[Facts], from: i64, to: i64) -> (Vec<Row>, usize) {
    let inside = |f: &&Facts| f.started_ms >= from && f.started_ms < to;
    let dictations = || facts.iter().filter(inside).filter(|f| f.dictation());
    let row = |f: &Facts, value_us: u64| Row {
        at_ms: f.started_ms,
        value_us,
        no_audio: f.no_audio,
        outcome: f.outcome,
    };
    let mut out: Vec<Row> = Vec::new();
    let population;
    match measure {
        Measure::KeyDown => {
            population = dictations().count();
            for f in dictations() {
                if let Some(us) = f.key_down_us {
                    out.push(row(f, us));
                }
            }
        }
        Measure::ReleaseToText => {
            population = dictations().count();
            for f in dictations()
                .filter(|f| matches!(f.outcome, Outcome::Pasted | Outcome::Copied) && !f.edit)
            {
                if let (Some(release), Some(insert)) = (f.release_us, f.insert_start_us) {
                    out.push(row(f, insert.saturating_sub(release)));
                }
            }
        }
        Measure::ReleaseToCard => {
            let acted: Vec<&Facts> = dictations()
                .filter(|f| f.outcome == Outcome::Acted)
                .collect();
            population = acted.len();
            for f in acted {
                if let Some(release) = f.release_us {
                    out.push(row(f, f.duration_us.saturating_sub(release)));
                }
            }
        }
        Measure::FirstWord => {
            let mut spoken = 0;
            for q in facts
                .iter()
                .filter(inside)
                .filter(|f| f.kind == Kind::Question)
            {
                let asked = all
                    .iter()
                    .filter(|d| d.dictation() && d.outcome == Outcome::Answered)
                    .filter_map(Facts::released_ms)
                    .filter(|r| *r <= q.started_ms && *r >= q.started_ms - QUESTION_GAP_MS)
                    .max();
                // A question typed in Chat has no dictation just before it: left out.
                let Some(released) = asked else { continue };
                if q.outcome == Outcome::Answered {
                    spoken += 1;
                }
                match q.first_token_us {
                    Some(first) => {
                        let value = (q.started_ms - released) as u64 * 1000 + first;
                        out.push(row(q, value));
                    }
                    // `--each` lists it with no first word; the measure leaves it out.
                    None => out.push(Row {
                        value_us: u64::MAX,
                        ..row(q, 0)
                    }),
                }
            }
            population = spoken;
        }
        Measure::ReleaseToReplaced => {
            let edits: Vec<&Facts> = dictations()
                .filter(|f| f.edit && matches!(f.outcome, Outcome::Pasted | Outcome::Copied))
                .collect();
            population = edits.len();
            for f in edits {
                if let (Some(release), Some(end)) = (f.release_us, f.insert_end_us) {
                    out.push(row(f, end.saturating_sub(release)));
                }
            }
        }
    }
    out.sort_by_key(|r| r.at_ms);
    (out, population)
}

/// The rows a measure judges: for first word, answered questions with a first word.
fn judged(measure: Measure, rows: &[Row]) -> Vec<Row> {
    rows.iter()
        .copied()
        .filter(|r| {
            measure != Measure::FirstWord
                || (r.outcome == Outcome::Answered && r.value_us != u64::MAX)
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
enum Status {
    Ok,
    Red(Vec<String>),
    TooFew,
    NotMeasured,
}

impl Status {
    fn word(&self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Red(_) => "red",
            Status::TooFew => "too_few",
            Status::NotMeasured => "not_measured",
        }
    }

    fn is_red(&self) -> bool {
        matches!(self, Status::Red(_) | Status::NotMeasured)
    }
}

/// One measure over one period.
#[derive(Debug, Clone)]
struct Result1 {
    measure: Measure,
    count: usize,
    p50_us: u64,
    p90_us: u64,
    over_150: usize,
    no_audio: usize,
    status: Status,
}

impl Result1 {
    fn over_150_pct(&self) -> f64 {
        if self.count == 0 {
            0.0
        } else {
            self.over_150 as f64 * 100.0 / self.count as f64
        }
    }
}

fn judge(measure: Measure, rows: &[Row], population: usize) -> Result1 {
    let rule = measure.rule();
    let rows = judged(measure, rows);
    let mut values: Vec<u64> = rows.iter().map(|r| r.value_us).collect();
    values.sort_unstable();
    let mut r = Result1 {
        measure,
        count: values.len(),
        p50_us: percentile(&values, 50),
        p90_us: percentile(&values, 90),
        over_150: values.iter().filter(|v| **v > SLOW_KEY_DOWN_US).count(),
        no_audio: rows.iter().filter(|r| r.no_audio).count(),
        status: Status::Ok,
    };
    if r.count < rule.min_count {
        // A measure that finds nothing while there was enough to find is a renamed span or a
        // lost stage, not a quiet day (R-20).
        r.status = if r.count == 0 && population >= rule.min_count {
            Status::NotMeasured
        } else {
            Status::TooFew
        };
        return r;
    }
    let mut reasons = Vec::new();
    if let Some(limit) = rule.share_over_150_pct
        && r.over_150_pct() > limit
    {
        reasons.push(format!(
            "{:.1}% over 150 ms (threshold {limit:.1}%)",
            r.over_150_pct()
        ));
    }
    if let Some(limit) = rule.median_over_ms
        && r.p50_us > limit * 1000
    {
        reasons.push(format!(
            "median {} ms (threshold {limit} ms)",
            r.p50_us / 1000
        ));
    }
    if let Some(limit) = rule.p90_over_ms
        && r.p90_us > limit * 1000
    {
        reasons.push(format!(
            "90th percentile {} ms (threshold {limit} ms)",
            r.p90_us / 1000
        ));
    }
    if !reasons.is_empty() {
        r.status = Status::Red(reasons);
    }
    r
}

/// One day, or the whole window.
#[derive(Debug, Clone)]
struct Period {
    name: String,
    dictations: usize,
    outcomes: [usize; 8],
    results: Vec<Result1>,
}

impl Period {
    fn result(&self, m: Measure) -> &Result1 {
        self.results
            .iter()
            .find(|r| r.measure == m)
            .expect("every measure is computed")
    }
}

fn period(name: String, facts: &[Facts], from: i64, to: i64) -> Period {
    let mut outcomes = [0; 8];
    let mut dictations = 0;
    for f in facts
        .iter()
        .filter(|f| f.dictation() && f.started_ms >= from && f.started_ms < to)
    {
        dictations += 1;
        let i = Outcome::ALL
            .iter()
            .position(|o| *o == f.outcome)
            .unwrap_or(7);
        outcomes[i] += 1;
    }
    let results = Measure::ALL
        .into_iter()
        .map(|m| {
            let (rows, population) = rows(m, facts, facts, from, to);
            judge(m, &rows, population)
        })
        .collect();
    Period {
        name,
        dictations,
        outcomes,
        results,
    }
}

/// `YYYY-MM-DD` of a day number (days since 1970-01-01).
fn date(day: i64) -> String {
    match time::Date::from_julian_day((day + UNIX_JULIAN_DAY) as i32) {
        Ok(d) => format!("{:04}-{:02}-{:02}", d.year(), u8::from(d.month()), d.day()),
        Err(_) => format!("day {day}"),
    }
}

/// The options of one report.
#[derive(Debug, Clone)]
struct Options {
    db: Option<PathBuf>,
    days: i64,
    now_ms: i64,
    utc_offset_min: i64,
    require: Vec<Measure>,
    idle_memory_kib: Option<u64>,
    idle_cpu_percent: Option<f64>,
    no_counts: bool,
    out: Option<PathBuf>,
    json: Option<PathBuf>,
    since_ms: Option<i64>,
    each: Option<Measure>,
    check: Option<PathBuf>,
    max_age_hours: i64,
}

fn system_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// `+0100`, `-0530` or `+01:00`, as `date +%z` prints, in minutes.
fn utc_offset(text: &str) -> Option<i64> {
    let (sign, rest) = match text.as_bytes().first()? {
        b'+' => (1, &text[1..]),
        b'-' => (-1, &text[1..]),
        _ => return None,
    };
    let digits: String = rest.chars().filter(|c| *c != ':').collect();
    if digits.len() != 4 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let hours: i64 = digits[..2].parse().ok()?;
    let minutes: i64 = digits[2..].parse().ok()?;
    (hours <= 14 && minutes < 60).then_some(sign * (hours * 60 + minutes))
}

impl Options {
    fn parse(args: &[String]) -> Result<Options, String> {
        let mut o = Options {
            db: None,
            days: 7,
            now_ms: system_now_ms(),
            utc_offset_min: 0,
            require: Vec::new(),
            idle_memory_kib: None,
            idle_cpu_percent: None,
            no_counts: false,
            out: None,
            json: None,
            since_ms: None,
            each: None,
            check: None,
            max_age_hours: 36,
        };
        let mut args = args.iter();
        while let Some(flag) = args.next() {
            let mut value = || {
                args.next()
                    .cloned()
                    .ok_or_else(|| format!("{flag} needs a value\n\n{USAGE}"))
            };
            let number = |v: String| {
                v.parse::<i64>()
                    .map_err(|_| format!("{flag} takes a whole number"))
            };
            let measure = |v: String| {
                Measure::parse(&v)
                    .ok_or_else(|| format!("{flag}: no measure of that name\n\n{USAGE}"))
            };
            match flag.as_str() {
                "--db" => o.db = Some(value()?.into()),
                "--days" => {
                    o.days = number(value()?)?;
                    if !(1..=400).contains(&o.days) {
                        return Err("--days takes 1 to 400".to_owned());
                    }
                }
                "--now-ms" => o.now_ms = number(value()?)?,
                "--utc-offset" => {
                    o.utc_offset_min = utc_offset(&value()?)
                        .ok_or_else(|| "--utc-offset takes +HHMM or -HHMM".to_owned())?;
                }
                "--require" => o.require.push(measure(value()?)?),
                "--idle-memory-kib" => {
                    o.idle_memory_kib = Some(
                        number(value()?)?
                            .try_into()
                            .map_err(|_| "--idle-memory-kib takes a positive number")?,
                    );
                }
                "--idle-cpu-percent" => {
                    let v = value()?;
                    o.idle_cpu_percent = Some(
                        v.parse::<f64>()
                            .ok()
                            .filter(|f| f.is_finite() && *f >= 0.0)
                            .ok_or("--idle-cpu-percent takes a number")?,
                    );
                }
                "--no-counts" => o.no_counts = true,
                "--out" => o.out = Some(value()?.into()),
                "--json" => o.json = Some(value()?.into()),
                "--since-ms" => o.since_ms = Some(number(value()?)?),
                "--each" => o.each = Some(measure(value()?)?),
                "--check" => o.check = Some(value()?.into()),
                "--max-age-hours" => o.max_age_hours = number(value()?)?,
                "--help" | "-h" => return Err(USAGE.to_owned()),
                other => return Err(format!("unknown option {other}\n\n{USAGE}")),
            }
        }
        if o.check.is_none() && o.db.is_none() {
            return Err(format!("--db is needed\n\n{USAGE}"));
        }
        if o.since_ms.is_some() != o.each.is_some() {
            return Err(format!("--since-ms and --each go together\n\n{USAGE}"));
        }
        Ok(o)
    }
}

/// Reads the store with `read`, in one read transaction, again if a writer started during a
/// read without locks (see [`TraceReader`]) or if the read failed; at most `READ_ATTEMPTS` times.
fn read_store<T>(
    path: &Path,
    mut read: impl FnMut(&TraceReader) -> Result<T, String>,
) -> Result<T, String> {
    // A read whose `-shm` is read-only can fail for a moment beside a writer: if it finds the
    // index's header mid-update and the writer has already let go by the time it checks, it
    // cannot repair the header (SQLite's SQLITE_READONLY_RECOVERY); and it cannot set a read
    // mark. The read is made again, read-only every time (immutable when no `-wal` is left,
    // read-only `-shm` otherwise; neither writes), 20 ms more apart each time, under a second in
    // all; one that still fails is "could not read".
    let mut last = "traces: the store changed during every read".to_owned();
    for attempt in 0..READ_ATTEMPTS {
        if attempt > 0 {
            std::thread::sleep(std::time::Duration::from_millis(20 * attempt as u64));
        }
        let reader = TraceReader::open_read_only(path).map_err(|e| e.message)?;
        let result = reader
            .begin_read()
            .map_err(|e| e.message)
            .and_then(|()| read(&reader))
            .and_then(|value| reader.end_read().map(|()| value).map_err(|e| e.message));
        match result {
            Ok(value) if reader.still_valid() => return Ok(value),
            Ok(_) => last = "traces: the store changed during every read".to_owned(),
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// How many times a read is made before the report says it could not read.
const READ_ATTEMPTS: usize = 10;

/// What was read: every trace's facts from `since_ms` on, or why there is nothing to read.
enum Read {
    Facts(Vec<Facts>),
    UnknownShape,
}

fn read_facts(path: &Path, since_ms: i64) -> Result<Read, String> {
    read_store(path, |reader| {
        if !reader.has_trace_tables().map_err(|e| e.message)? {
            return Ok(Read::UnknownShape);
        }
        let traces = reader
            .traces_since(since_ms, usize::MAX)
            .map_err(|e| e.message)?;
        Ok(Read::Facts(traces.iter().map(Facts::of).collect()))
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    Green,
    Red,
    NoData,
}

impl Verdict {
    fn word(self) -> &'static str {
        match self {
            Verdict::Green => "green",
            Verdict::Red => "red",
            Verdict::NoData => "no_data",
        }
    }

    fn code(self) -> u8 {
        match self {
            Verdict::Green => 0,
            Verdict::Red => 1,
            Verdict::NoData => 3,
        }
    }
}

/// The idle sample, when the nightly took one.
#[derive(Debug, Clone, Copy)]
struct Idle {
    memory_mb: Option<f64>,
    cpu_pct: Option<f64>,
}

struct Report {
    verdict: Verdict,
    lines: Vec<String>,
    window: Option<(String, String)>,
    periods: Vec<Period>,
    idle: Idle,
    no_counts: bool,
    utc_offset_min: i64,
    days: i64,
    now_ms: i64,
}

fn build(o: &Options, read: Read) -> Report {
    let offset_ms = o.utc_offset_min * 60_000;
    let today = (o.now_ms + offset_ms).div_euclid(DAY_MS);
    let first = today - o.days;
    let start = |day: i64| day * DAY_MS - offset_ms;
    let idle = Idle {
        memory_mb: o.idle_memory_kib.map(|k| k as f64 / 1024.0),
        cpu_pct: o.idle_cpu_percent,
    };
    let mut report = Report {
        verdict: Verdict::NoData,
        lines: Vec::new(),
        window: Some((date(first), date(today - 1))),
        periods: Vec::new(),
        idle,
        no_counts: o.no_counts,
        utc_offset_min: o.utc_offset_min,
        days: o.days,
        now_ms: o.now_ms,
    };
    let facts = match read {
        Read::Facts(facts) => facts,
        Read::UnknownShape => {
            report
                .lines
                .push("No data: this file is not a trace store this report knows.".to_owned());
            return report;
        }
    };
    let window = period("window".to_owned(), &facts, start(first), start(today));
    let days: Vec<Period> = (first..today)
        .map(|day| period(date(day), &facts, start(day), start(day + 1)))
        .collect();
    let mut red = Vec::new();
    let last = days.last();
    for m in Measure::ALL {
        let w = window.result(m);
        // The first day of the latest run of red days: red since then, without a break.
        let red_day = |d: &Period| d.result(m).status.is_red();
        let since = days.iter().rposition(red_day).map(|last| {
            let first = days[..last]
                .iter()
                .rposition(|d| !red_day(d))
                .map_or(0, |i| i + 1);
            days[first].name.clone()
        });
        match &w.status {
            Status::Red(reasons) => red.push(format!(
                "{}: red, {}{}",
                m.title(),
                reasons.join(", "),
                since.map(|d| format!(", since {d}")).unwrap_or_default()
            )),
            Status::NotMeasured => red.push(format!(
                "{}: not measured: the window holds dictations but none gave this measure{}",
                m.title(),
                since.map(|d| format!(", since {d}")).unwrap_or_default()
            )),
            Status::TooFew if o.require.contains(&m) => {
                red.push(format!("{}: too few, and it is required", m.title()));
            }
            _ => {}
        }
        if let Some(day) = last
            && !w.status.is_red()
        {
            match &day.result(m).status {
                Status::Red(reasons) => red.push(format!(
                    "{}: red on the last day, {}: {}",
                    m.title(),
                    day.name,
                    reasons.join(", ")
                )),
                Status::NotMeasured => red.push(format!(
                    "{}: not measured on the last day, {}",
                    m.title(),
                    day.name
                )),
                _ => {}
            }
        }
    }
    let unknown = facts
        .iter()
        .filter(|f| {
            f.kind == Kind::Unknown && f.started_ms >= start(first) && f.started_ms < start(today)
        })
        .count();
    if unknown >= UNKNOWN_ROOTS_RED {
        red.push(format!(
            "Traces: not measured: {unknown} traces in the window have a root span this report does not know (a renamed span?)"
        ));
    }
    if let Some(mb) = idle.memory_mb
        && mb > IDLE_MEMORY_MB
    {
        red.push(format!(
            "Idle memory: red, {mb:.1} MB (threshold {IDLE_MEMORY_MB:.0} MB)"
        ));
    }
    if let Some(cpu) = idle.cpu_pct
        && cpu > IDLE_CPU_PCT
    {
        red.push(format!(
            "Idle processor: red, {cpu:.2}% (threshold {IDLE_CPU_PCT:.1}%)"
        ));
    }
    report.verdict = if !red.is_empty() {
        Verdict::Red
    } else if window.dictations == 0 {
        red.push("No data: no dictation in the window.".to_owned());
        Verdict::NoData
    } else if window.result(Measure::KeyDown).status == Status::Ok
        && window.result(Measure::ReleaseToText).status == Status::Ok
    {
        Verdict::Green
    } else {
        red.push("No data: too few dictations to judge key-down and release to text.".to_owned());
        Verdict::NoData
    };
    report.lines = red;
    report.periods = std::iter::once(window).chain(days).collect();
    report
}

fn ms(us: u64) -> u64 {
    us / 1000
}

fn offset_text(minutes: i64) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let m = minutes.abs();
    format!("UTC{sign}{:02}:{:02}", m / 60, m % 60)
}

impl Report {
    fn markdown(&self) -> String {
        let mut s = String::from("# Budget report\n\n");
        if let Some((from, to)) = &self.window {
            s.push_str(&format!(
                "Window: {} whole days, {from} to {to} ({}).\n",
                self.days,
                offset_text(self.utc_offset_min)
            ));
        }
        let verdict = match self.verdict {
            Verdict::Green => "green",
            Verdict::Red => "red",
            Verdict::NoData => "no data",
        };
        s.push_str(&format!("Verdict: {verdict}\n\n"));
        for line in &self.lines {
            s.push_str(&format!("- {line}\n"));
        }
        if let Some(window) = self.periods.first() {
            s.push_str("\n## The window\n\n");
            if self.no_counts {
                s.push_str("| Measure | Status | Median ms | 90th ms | Over 150 ms |\n");
                s.push_str("| --- | --- | --- | --- | --- |\n");
            } else {
                s.push_str("| Measure | Status | Rows | Median ms | 90th ms | Over 150 ms |\n");
                s.push_str("| --- | --- | --- | --- | --- | --- |\n");
            }
            for r in &window.results {
                let (p50, p90) = if r.count == 0 {
                    ("-".to_owned(), "-".to_owned())
                } else {
                    (ms(r.p50_us).to_string(), ms(r.p90_us).to_string())
                };
                let share = if r.measure == Measure::KeyDown && r.count > 0 {
                    format!("{:.1}%", r.over_150_pct())
                } else {
                    "-".to_owned()
                };
                let status = r.status.word().replace('_', " ");
                if self.no_counts {
                    s.push_str(&format!(
                        "| {} | {status} | {p50} | {p90} | {share} |\n",
                        r.measure.title()
                    ));
                } else {
                    s.push_str(&format!(
                        "| {} | {status} | {} | {p50} | {p90} | {share} |\n",
                        r.measure.title(),
                        r.count
                    ));
                }
            }
            s.push_str("\n## Per day\n\n");
            s.push_str(
                "| Day | Enough to count | Key-down median / 90th ms | Over 150 ms | Release to text median / 90th ms | Card median ms | First word median ms | Replaced median ms | Colour |\n",
            );
            s.push_str("| --- | --- | --- | --- | --- | --- | --- | --- | --- |\n");
            for day in self.periods.iter().skip(1) {
                let median = |m: Measure| {
                    let r = day.result(m);
                    if r.count == 0 {
                        "-".to_owned()
                    } else {
                        ms(r.p50_us).to_string()
                    }
                };
                let both = |m: Measure| {
                    let r = day.result(m);
                    if r.count == 0 {
                        "-".to_owned()
                    } else {
                        format!("{} / {}", ms(r.p50_us), ms(r.p90_us))
                    }
                };
                let kd = day.result(Measure::KeyDown);
                let share = if kd.count == 0 {
                    "-".to_owned()
                } else {
                    format!("{:.1}%", kd.over_150_pct())
                };
                let colour = if day.results.iter().any(|r| r.status.is_red()) {
                    "red"
                } else if day.result(Measure::KeyDown).status == Status::Ok
                    && day.result(Measure::ReleaseToText).status == Status::Ok
                {
                    "green"
                } else {
                    "no data"
                };
                s.push_str(&format!(
                    "| {} | {} | {} | {share} | {} | {} | {} | {} | {colour} |\n",
                    day.name,
                    if day.dictations >= ENOUGH_DICTATIONS {
                        "yes"
                    } else {
                        "no"
                    },
                    both(Measure::KeyDown),
                    both(Measure::ReleaseToText),
                    median(Measure::ReleaseToCard),
                    median(Measure::FirstWord),
                    median(Measure::ReleaseToReplaced),
                ));
            }
            if !self.no_counts {
                let failed = window.outcomes[4];
                s.push_str(&format!(
                    "\nDictations in the window by outcome: {}; failed {:.1}%. Key-down rows released before any audio: {}.\n",
                    Outcome::ALL
                        .iter()
                        .zip(window.outcomes)
                        .map(|(o, n)| format!("{} {n}", o.word()))
                        .collect::<Vec<_>>()
                        .join(", "),
                    if window.dictations == 0 {
                        0.0
                    } else {
                        failed as f64 * 100.0 / window.dictations as f64
                    },
                    window.result(Measure::KeyDown).no_audio
                ));
            }
        }
        s.push_str(&match (self.idle.memory_mb, self.idle.cpu_pct) {
            (None, None) => "\nIdle: not sampled (the app was not running, or no sample was given).\n".to_owned(),
            (memory, cpu) => format!(
                "\nIdle: memory of all processes {} (threshold {IDLE_MEMORY_MB:.0} MB); processor over the sample {} (threshold {IDLE_CPU_PCT:.1}%).\n",
                memory.map_or("not sampled".to_owned(), |m| format!("{m:.1} MB")),
                cpu.map_or("not sampled".to_owned(), |c| format!("{c:.2}%")),
            ),
        });
        s.push_str(&format!(
            "\nThresholds: {}.\n",
            if THRESHOLDS_AGREED {
                format!("agreed from the owner's last 30 days ({OWNERS_30_DAYS})")
            } else {
                "the starting values of spec 671 section 7.4, not agreed until the owner's last 30 days are read (slice 2, step 3)".to_owned()
            }
        ));
        s.push_str(
            "Filters: dictation traces only; key-down is the microphone span, counting a dictation released before any audio with its full length; release to text is the end of capture to the start of insert, for pasted and copied dictations that are not voice edits; voice edits are measured as release to replaced; questions typed in Chat are left out. A measure needs 20 rows (10 for cards, first words and edits) or it is too few, not red; none at all while there were enough dictations is not measured, and red.\n",
        );
        s
    }

    fn json(&self) -> Value {
        let measure = |r: &Result1, since: Option<String>| {
            let mut m = Map::new();
            m.insert("status".into(), json!(r.status.word()));
            if !self.no_counts {
                m.insert("count".into(), json!(r.count));
            }
            if r.count > 0 {
                m.insert("p50_ms".into(), json!(ms(r.p50_us)));
                m.insert("p90_ms".into(), json!(ms(r.p90_us)));
                if r.measure == Measure::KeyDown {
                    let pct = (r.over_150_pct() * 10.0).round() / 10.0;
                    m.insert("over_150_pct".into(), json!(pct));
                }
            }
            if r.measure == Measure::KeyDown && !self.no_counts {
                m.insert("no_audio".into(), json!(r.no_audio));
            }
            if let Status::Red(reasons) = &r.status {
                m.insert("reasons".into(), json!(reasons));
            }
            if let Some(day) = since {
                m.insert("since".into(), json!(day));
            }
            Value::Object(m)
        };
        let days = &self.periods.get(1..).unwrap_or_default();
        let periods: Vec<Value> = self
            .periods
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let mut measures = Map::new();
                for r in &p.results {
                    let since = (i == 0)
                        .then(|| {
                            days.iter()
                                .find(|d| d.result(r.measure).status.is_red())
                                .map(|d| d.name.clone())
                        })
                        .flatten();
                    measures.insert(r.measure.id().into(), measure(r, since));
                }
                let mut v = Map::new();
                v.insert("name".into(), json!(p.name));
                v.insert("enough".into(), json!(p.dictations >= ENOUGH_DICTATIONS));
                if !self.no_counts {
                    v.insert("dictations".into(), json!(p.dictations));
                    let outcomes: Map<String, Value> = Outcome::ALL
                        .iter()
                        .zip(p.outcomes)
                        .map(|(o, n)| (o.word().to_owned(), json!(n)))
                        .collect();
                    v.insert("outcomes".into(), Value::Object(outcomes));
                }
                v.insert("measures".into(), Value::Object(measures));
                Value::Object(v)
            })
            .collect();
        let idle = |value: Option<f64>, limit: f64| match value {
            None => json!({ "status": "not_sampled" }),
            Some(v) => json!({
                "status": if v > limit { "red" } else { "ok" },
                "value": (v * 100.0).round() / 100.0,
                "threshold": limit,
            }),
        };
        json!({
            "verdict": self.verdict.word(),
            "lines": self.lines,
            "generated_ms": self.now_ms,
            "window": self.window.as_ref().map(|(from, to)| json!({
                "from": from,
                "to": to,
                "days": self.days,
                "utc_offset_min": self.utc_offset_min,
            })),
            "thresholds_agreed": THRESHOLDS_AGREED,
            "periods": periods,
            "idle": {
                "memory": idle(self.idle.memory_mb, IDLE_MEMORY_MB),
                "cpu": idle(self.idle.cpu_pct, IDLE_CPU_PCT),
            },
        })
    }
}

/// `--check`: the coordinator's morning read of the nightly's `latest.json` (design 4.5).
fn check(o: &Options, path: &Path) -> u8 {
    let read = std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
    let Some(result) = read else {
        println!("red: no readable result");
        return 1;
    };
    let written = result["generated_ms"].as_i64().unwrap_or(i64::MIN);
    if o.now_ms.saturating_sub(written) > o.max_age_hours * 60 * 60 * 1000 {
        println!(
            "red: the last result is older than {} hours",
            o.max_age_hours
        );
        return 1;
    }
    match result["verdict"].as_str() {
        Some("green") => {
            println!("green");
            0
        }
        Some("red") => {
            println!("red");
            1
        }
        Some("could_not_read") => {
            println!("red: the last run could not read the store");
            1
        }
        Some("no_data") => {
            println!("no data");
            3
        }
        _ => {
            println!("red: the last result has no verdict this check knows");
            1
        }
    }
}

/// `--each`: one line per row of a measure since a moment, oldest first.
fn each(o: &Options, db: &Path, measure: Measure, since: i64) -> Result<(), String> {
    let facts = match read_facts(db, since - QUESTION_GAP_MS * 2)? {
        Read::Facts(f) => f,
        Read::UnknownShape => return Err("not a trace store this report knows".to_owned()),
    };
    let (rows, _) = rows(
        measure,
        &facts,
        &facts,
        since,
        o.now_ms.saturating_add(DAY_MS),
    );
    for r in rows {
        let value = if r.value_us == u64::MAX {
            "-".to_owned()
        } else {
            ms(r.value_us).to_string()
        };
        if measure == Measure::FirstWord {
            println!("{} {value}", r.outcome.word());
        } else {
            println!("{value}");
        }
    }
    Ok(())
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    std::fs::write(path, text).map_err(|e| format!("writing a result file: {e}"))
}

/// `hyperme-quality budgets ...`.
pub fn main(args: &[String]) -> ExitCode {
    let o = match Options::parse(args) {
        Ok(o) => o,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    if let Some(path) = &o.check {
        return ExitCode::from(check(&o, path));
    }
    let db = o.db.clone().expect("checked by parse");
    if let (Some(measure), Some(since)) = (o.each, o.since_ms) {
        return match each(&o, &db, measure, since) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                eprintln!("could not read the store: {message}");
                ExitCode::from(2)
            }
        };
    }
    let offset_ms = o.utc_offset_min * 60_000;
    let today = (o.now_ms + offset_ms).div_euclid(DAY_MS);
    // A question's dictation may end just before the window opens.
    let since = (today - o.days) * DAY_MS - offset_ms - QUESTION_GAP_MS * 2;
    let read = match read_facts(&db, since) {
        Ok(read) => read,
        Err(message) => {
            eprintln!("could not read the store: {message}");
            if let Some(path) = &o.json {
                let failed = json!({ "verdict": "could_not_read", "generated_ms": o.now_ms });
                let _ = write(path, &failed.to_string());
            }
            return ExitCode::from(2);
        }
    };
    let report = build(&o, read);
    let text = report.markdown();
    print!("{text}");
    let written = o
        .out
        .as_ref()
        .map_or(Ok(()), |path| write(path, &text))
        .and_then(|()| {
            o.json.as_ref().map_or(Ok(()), |path| {
                write(path, &format!("{:#}\n", report.json()))
            })
        });
    if let Err(message) = written {
        eprintln!("{message}");
        return ExitCode::from(2);
    }
    ExitCode::from(report.verdict.code())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    /// A read made without locks is thrown away and made again when a writer starts meanwhile
    /// (the `-wal` appears): the second read is the one used.
    #[test]
    fn a_read_overtaken_by_a_writer_is_read_again() {
        let dir =
            std::env::temp_dir().join(format!("hyperme-budgets-reread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("history.sqlite3");
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch("PRAGMA journal_mode = WAL; CREATE TABLE t (x);")
            .unwrap();
        drop(db);
        assert!(!dir.join("history.sqlite3-wal").exists());
        let calls = Cell::new(0);
        let writer = RefCell::new(None);
        let got = read_store(&path, |_| {
            calls.set(calls.get() + 1);
            if calls.get() == 1 {
                // The app starts during the first read.
                let w = rusqlite::Connection::open(&path).unwrap();
                w.execute_batch("INSERT INTO t VALUES (1);").unwrap();
                *writer.borrow_mut() = Some(w);
            }
            Ok(calls.get())
        })
        .unwrap();
        assert_eq!(got, 2);
        drop(writer);
    }

    /// A read that fails for a moment (a read-only `-shm` beside a writer) is made again, and
    /// one that keeps failing ends after a few tries as "could not read", with its own reason.
    #[test]
    fn a_failed_read_is_made_again_a_few_times() {
        let dir =
            std::env::temp_dir().join(format!("hyperme-budgets-retry-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("history.sqlite3");
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute_batch("CREATE TABLE t (x);")
            .unwrap();
        let calls = Cell::new(0);
        let got = read_store(&path, |_| {
            calls.set(calls.get() + 1);
            if calls.get() < 3 {
                Err("traces: attempt to write a readonly database".to_owned())
            } else {
                Ok(calls.get())
            }
        });
        assert_eq!(got, Ok(3));
        calls.set(0);
        let got: Result<(), String> = read_store(&path, |_| {
            calls.set(calls.get() + 1);
            Err("traces: no read mark".to_owned())
        });
        assert_eq!(got, Err("traces: no read mark".to_owned()));
        assert_eq!(calls.get(), READ_ATTEMPTS);
    }

    /// Each read is one read transaction: a row the app commits while the report reads is not
    /// half seen, so every query of one read gives numbers from the same moment.
    #[test]
    fn a_read_sees_one_moment() {
        let dir =
            std::env::temp_dir().join(format!("hyperme-budgets-moment-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("history.sqlite3");
        let writer = rusqlite::Connection::open(&path).unwrap();
        writer
            .execute_batch(
                "PRAGMA journal_mode = WAL; CREATE TABLE trace (id INTEGER PRIMARY KEY);
                 INSERT INTO trace VALUES (1);",
            )
            .unwrap();
        let (first, second) = read_store(&path, |reader| {
            let first = reader.count().map_err(|e| e.message)?;
            writer.execute("INSERT INTO trace VALUES (2)", []).unwrap();
            let second = reader.count().map_err(|e| e.message)?;
            Ok((first, second))
        })
        .unwrap();
        assert_eq!((first, second), (1, 1));
    }

    /// The same when the writer starts, writes and quits during the read (review of PR 837):
    /// no `-wal` is left to see, but the main file changed, so the read is made again.
    #[test]
    fn a_read_overtaken_by_a_writer_that_quit_is_read_again() {
        let dir = std::env::temp_dir().join(format!("hyperme-budgets-quit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("history.sqlite3");
        let db = rusqlite::Connection::open(&path).unwrap();
        db.execute_batch("PRAGMA journal_mode = WAL; CREATE TABLE t (x);")
            .unwrap();
        drop(db);
        let calls = Cell::new(0);
        let got = read_store(&path, |_| {
            calls.set(calls.get() + 1);
            if calls.get() == 1 {
                let w = rusqlite::Connection::open(&path).unwrap();
                w.execute_batch("INSERT INTO t VALUES (zeroblob(100000));")
                    .unwrap();
                drop(w);
                assert!(!dir.join("history.sqlite3-wal").exists());
            }
            Ok(calls.get())
        })
        .unwrap();
        assert_eq!(got, 2);
    }

    /// The fields the measures read are the ones core declares under those spans (review of
    /// PR 837): a rename in core fails here instead of quietly emptying a measure.
    #[test]
    fn the_fields_read_are_declared_by_core() {
        for (span, field) in [NO_AUDIO, EDIT_READ] {
            let declared = SCHEMA
                .iter()
                .find(|(name, _)| *name == span)
                .is_some_and(|(_, fields)| fields.iter().any(|(f, _)| *f == field));
            assert!(declared, "core declares no field {field} on span {span}");
        }
    }

    #[test]
    fn offsets_read_as_date_prints_them() {
        assert_eq!(utc_offset("+0100"), Some(60));
        assert_eq!(utc_offset("-0530"), Some(-330));
        assert_eq!(utc_offset("+01:00"), Some(60));
        assert_eq!(utc_offset("0100"), None);
        assert_eq!(utc_offset("+2500"), None);
        assert_eq!(date(20_000), "2024-10-04");
    }
}
