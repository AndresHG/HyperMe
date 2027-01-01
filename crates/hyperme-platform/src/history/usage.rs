//! Daily usage totals for Insights (specs/235-insights, R-1 to R-5): one row a local day of
//! numbers, and words per app for that day. No text is kept. The rows outlive the dictations
//! they count, so all-time totals and streaks survive retention; Reset stats and Clear history
//! delete them.

use hyperme_core::schedule::Zone;
use hyperme_core::usage::{self, CommandOutcome, DayApps, HistoryWeek, Insights, UsageDay};
use rusqlite::{Connection, OptionalExtension, params};
use time::{Date, UtcDateTime, UtcOffset};

use super::{HEADER_BYTES, SAMPLE_RATE, SqliteHistory, error};
use hyperme_core::traits::Error;

/// A command outcome's column in `usage_day`.
fn command_column(outcome: CommandOutcome) -> String {
    format!("commands_{}", outcome.as_str())
}

/// The commands' columns, in [`CommandOutcome::ALL`] order.
fn command_columns() -> Vec<String> {
    CommandOutcome::ALL
        .into_iter()
        .map(command_column)
        .collect()
}

/// What one finished dictation adds to its day (R-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DictationUsage<'a> {
    pub words: u64,
    pub speaking_ms: u64,
    /// Substitutions the dictionary made.
    pub replacements: u64,
    /// Words cleanup changed between the transcript and the pasted text.
    pub cleanup_words: u64,
    /// The app it went into; numbers only otherwise.
    pub app: Option<&'a str>,
}

/// UTC, until the app gives the Mac's zone.
pub(super) struct Utc;

impl Zone for Utc {
    fn offset_at(&self, _: UtcDateTime) -> UtcOffset {
        UtcOffset::UTC
    }
}

pub(super) fn create(db: &Connection) -> Result<(), Error> {
    db.execute_batch(&format!(
        "CREATE TABLE IF NOT EXISTS usage_day (
            day TEXT PRIMARY KEY,
            dictations INTEGER NOT NULL DEFAULT 0,
            words INTEGER NOT NULL DEFAULT 0,
            speaking_ms INTEGER NOT NULL DEFAULT 0,
            replacements INTEGER NOT NULL DEFAULT 0,
            cleanup_words INTEGER NOT NULL DEFAULT 0,
            {} INTEGER NOT NULL DEFAULT 0,
            questions INTEGER NOT NULL DEFAULT 0
        ) WITHOUT ROWID;
        CREATE TABLE IF NOT EXISTS usage_app (
            day TEXT NOT NULL,
            app TEXT NOT NULL,
            words INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (day, app)
        ) WITHOUT ROWID;
        CREATE TABLE IF NOT EXISTS usage_meta (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        ) WITHOUT ROWID;",
        command_columns().join(" INTEGER NOT NULL DEFAULT 0,\n            ")
    ))
    .map_err(|e| error(format!("creating the usage tables: {e}")))
}

/// `YYYY-MM-DD`, which sorts as dates do.
fn day_key(day: Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        day.year(),
        u8::from(day.month()),
        day.day()
    )
}

fn parse_day(key: &str) -> Option<Date> {
    let mut parts = key.splitn(3, '-');
    let year = parts.next()?.parse().ok()?;
    let month = parts.next()?.parse::<u8>().ok()?.try_into().ok()?;
    let day = parts.next()?.parse().ok()?;
    Date::from_calendar_date(year, month, day).ok()
}

/// The local date of `ms` since the epoch in `zone`.
fn local_date(zone: &dyn Zone, ms: i64) -> Date {
    let at = UtcDateTime::from_unix_timestamp_nanos(i128::from(ms) * 1_000_000)
        .unwrap_or(UtcDateTime::UNIX_EPOCH);
    at.to_offset(zone.offset_at(at)).date()
}

/// Milliseconds since the epoch at 00:00 on `day` in `zone`, with the offset that held then.
fn local_midnight_ms(zone: &dyn Zone, day: Date) -> i64 {
    let midnight = UtcDateTime::new(day, time::Time::MIDNIGHT);
    // The offset at a first guess, then at the instant it gives: right on either side of a
    // change, which never falls at midnight in the zones that have one.
    let guess =
        midnight - time::Duration::seconds(i64::from(zone.offset_at(midnight).whole_seconds()));
    let offset = zone.offset_at(guess);
    (midnight.unix_timestamp() - i64::from(offset.whole_seconds())) * 1000
}

/// The `usage_meta` key set once the history has been counted in (R-5).
const FILLED: &str = "filled";

impl SqliteHistory {
    /// The zone a day starts in: the Mac's, from the app. UTC until it is set.
    pub fn set_usage_zone(&mut self, zone: Box<dyn Zone + Send>) {
        self.zone = zone;
    }

    /// **Keep usage stats** (R-4): off, nothing is added to the totals.
    pub fn set_keep_usage(&mut self, keep: bool) {
        self.keep_usage = keep;
    }

    fn today(&self) -> String {
        day_key(local_date(self.zone.as_ref(), (self.now)()))
    }

    /// Adds a finished dictation to today's totals (R-1).
    pub fn record_dictation(&mut self, usage: &DictationUsage<'_>) -> Result<(), Error> {
        if !self.keep_usage {
            return Ok(());
        }
        let day = self.today();
        let tx = Self::sql(self.db.unchecked_transaction())?;
        Self::sql(tx.execute(
            "INSERT INTO usage_day (day, dictations, words, speaking_ms, replacements, cleanup_words)
             VALUES (?1, 1, ?2, ?3, ?4, ?5)
             ON CONFLICT (day) DO UPDATE SET dictations = dictations + 1,
                words = words + ?2, speaking_ms = speaking_ms + ?3,
                replacements = replacements + ?4, cleanup_words = cleanup_words + ?5",
            params![
                day,
                usage.words as i64,
                usage.speaking_ms as i64,
                usage.replacements as i64,
                usage.cleanup_words as i64
            ],
        ))?;
        if let Some(app) = usage.app.filter(|a| !a.is_empty()) {
            Self::sql(tx.execute(
                "INSERT INTO usage_app (day, app, words) VALUES (?1, ?2, ?3)
                 ON CONFLICT (day, app) DO UPDATE SET words = words + ?3",
                params![day, app, usage.words as i64],
            ))?;
        }
        Self::sql(tx.commit())
    }

    /// Adds a finished command to today's totals, by outcome (R-1).
    pub fn record_command(&mut self, outcome: CommandOutcome) -> Result<(), Error> {
        self.add_to_today(&command_column(outcome))
    }

    /// Moves one command from `from` to `to` on the local day of `ms` (a command undone after
    /// it was counted). Nothing changes when that day has no totals (reset since).
    pub(super) fn move_command_count(
        &mut self,
        ms: i64,
        from: CommandOutcome,
        to: CommandOutcome,
    ) -> Result<(), Error> {
        if !self.keep_usage {
            return Ok(());
        }
        let day = day_key(local_date(self.zone.as_ref(), ms));
        let (from, to) = (command_column(from), command_column(to));
        Self::sql(self.db.execute(
            &format!(
                "UPDATE usage_day SET {from} = MAX({from} - 1, 0), {to} = {to} + 1
                 WHERE day = ?1 AND {from} > 0"
            ),
            params![day],
        ))?;
        Ok(())
    }

    /// The next local midnight after `ms` in the history's zone, across a daylight-saving
    /// change: a command's Undo lasts until then (spec 27, R-15a, C-5).
    pub(super) fn next_local_midnight_ms(&self, ms: i64) -> i64 {
        let zone = self.zone.as_ref();
        let day = local_date(zone, ms);
        local_midnight_ms(zone, day.next_day().unwrap_or(day))
    }

    /// Adds a question asked to today's totals (R-1). Called by Chat's store as each turn is
    /// added.
    pub(super) fn record_question(&mut self) -> Result<(), Error> {
        self.add_to_today("questions")
    }

    fn add_to_today(&mut self, column: &str) -> Result<(), Error> {
        if !self.keep_usage {
            return Ok(());
        }
        let day = self.today();
        Self::sql(self.db.execute(
            &format!(
                "INSERT INTO usage_day (day, {column}) VALUES (?1, 1)
                 ON CONFLICT (day) DO UPDATE SET {column} = {column} + 1"
            ),
            params![day],
        ))?;
        Ok(())
    }

    /// Every day with totals, oldest first.
    pub fn usage_days(&self) -> Result<Vec<UsageDay>, Error> {
        let mut query = Self::sql(self.db.prepare(&format!(
            "SELECT day, dictations, words, speaking_ms, replacements, cleanup_words, {},
             questions FROM usage_day ORDER BY day",
            command_columns().join(", ")
        )))?;
        let rows = Self::sql(query.query_map([], |r| {
            let n = |i: usize| r.get::<_, i64>(i).map(|v| v.max(0) as u64);
            let mut commands = [0; 6];
            for (i, c) in commands.iter_mut().enumerate() {
                *c = n(6 + i)?;
            }
            Ok((
                r.get::<_, String>(0)?,
                UsageDay {
                    day: Date::MIN,
                    dictations: n(1)?,
                    words: n(2)?,
                    speaking_ms: n(3)?,
                    replacements: n(4)?,
                    cleanup_words: n(5)?,
                    commands,
                    questions: n(12)?,
                },
            ))
        }))?;
        let mut days = Vec::new();
        for row in rows {
            let (key, mut day) = Self::sql(row)?;
            if let Some(date) = parse_day(&key) {
                day.day = date;
                days.push(day);
            }
        }
        Ok(days)
    }

    /// Words per app from `from` to `to`, both included, most words first.
    pub fn usage_apps(&self, from: Date, to: Date) -> Result<Vec<(String, u64)>, Error> {
        let mut query = Self::sql(self.db.prepare(
            "SELECT app, SUM(words) AS total FROM usage_app WHERE day >= ?1 AND day <= ?2
             GROUP BY app ORDER BY total DESC, app",
        ))?;
        let rows = Self::sql(query.query_map(params![day_key(from), day_key(to)], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?.max(0) as u64))
        }))?;
        Self::sql(rows.collect())
    }

    /// Words per app per day from `from` to `to`, both included, most words first each day:
    /// the grid's top app (R-8).
    pub fn usage_app_days(&self, from: Date, to: Date) -> Result<Vec<DayApps>, Error> {
        let mut query = Self::sql(self.db.prepare(
            "SELECT day, app, words FROM usage_app WHERE day >= ?1 AND day <= ?2
             ORDER BY day, words DESC, app",
        ))?;
        let rows = Self::sql(query.query_map(params![day_key(from), day_key(to)], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?.max(0) as u64,
            ))
        }))?;
        let mut days: Vec<DayApps> = Vec::new();
        for row in rows {
            let (key, app, words) = Self::sql(row)?;
            let Some(day) = parse_day(&key) else { continue };
            match days.last_mut() {
                Some(last) if last.day == day => last.apps.push((app, words)),
                _ => days.push(DayApps {
                    day,
                    apps: vec![(app, words)],
                }),
            }
        }
        Ok(days)
    }

    /// Every number on the Insights page in one read (R-15): the daily totals, the grid page's
    /// apps, and this week's words and time saved from the history exactly as the Home page
    /// counts them (R-10). `tasks` is done this week and all time, from the task store (R-6).
    /// Every boundary (the week, the grid, the streaks) is a local date in the store's zone, so
    /// the history's words this week and the daily totals' commands this week always start on
    /// the same Monday midnight, also when a daylight-saving change falls inside the week.
    pub fn insights(&self, page: u32, now_ms: i64, tasks: (u64, u64)) -> Result<Insights, Error> {
        let today = local_date(self.zone.as_ref(), now_ms);
        let days = self.usage_days()?;
        let (from, to) = usage::grid_range(today, page);
        let day_apps = self.usage_app_days(from, to)?;
        let apps = self.usage_apps(usage::window_start(today), today)?;
        let monday = local_midnight_ms(self.zone.as_ref(), usage::week_start(today));
        let stats = self.stats_since(monday, now_ms)?;
        let week = HistoryWeek {
            words: stats.words_this_week,
            seconds_saved: stats.seconds_saved,
        };
        Ok(usage::insights(
            &days, today, page, week, apps, &day_apps, tasks,
        ))
    }

    /// **Reset stats** (R-3): the totals go. The history is not counted in again.
    pub fn reset_usage(&mut self) -> Result<(), Error> {
        Self::sql(self.db.execute_batch(&format!(
            "DELETE FROM usage_day; DELETE FROM usage_app;
             INSERT OR IGNORE INTO usage_meta (key, value) VALUES ('{FILLED}', '1');"
        )))?;
        self.words_went();
        Ok(())
    }

    /// **Clear history** (R-3): every dictation, every chat and the totals.
    pub fn clear_history(&mut self) -> Result<(), Error> {
        let ids = self.ids("SELECT id FROM dictations WHERE id > ?1", i64::MIN)?;
        for id in ids {
            self.delete(id)?;
        }
        self.clear_chats()?;
        self.clear_commands()?;
        self.reset_usage()
    }

    /// R-5: on the first run with totals, counts in what the history still holds: done
    /// dictations (not voice edits) and Chat's questions. Fixes start at zero. Runs once; while
    /// Keep usage stats is off it waits. Returns whether it filled.
    pub fn fill_usage(&mut self) -> Result<bool, Error> {
        if !self.keep_usage {
            return Ok(false);
        }
        let filled: Option<String> = Self::sql(
            self.db
                .query_row(
                    "SELECT value FROM usage_meta WHERE key = ?1",
                    params![FILLED],
                    |r| r.get(0),
                )
                .optional(),
        )?;
        if filled.is_some() {
            return Ok(false);
        }
        let mut rows: Vec<(String, Option<String>, u64, u64)> = Vec::new();
        {
            let mut query = Self::sql(self.db.prepare(
                "SELECT started_ms, app, text, audio_bytes FROM dictations
                 WHERE state = 'done' AND kind IS NOT 'edit'",
            ))?;
            let mut found = Self::sql(query.query([]))?;
            while let Some(r) = Self::sql(found.next())? {
                let started: i64 = Self::sql(r.get(0))?;
                let app: Option<String> = Self::sql(r.get(1))?;
                let text: Option<String> = Self::sql(r.get(2))?;
                let bytes = Self::sql(r.get::<_, i64>(3))?.max(0) as u64;
                let words = text.map_or(0, |t| t.split_whitespace().count() as u64);
                let ms = bytes.saturating_sub(HEADER_BYTES) * 1000 / (u64::from(SAMPLE_RATE) * 2);
                rows.push((
                    day_key(local_date(self.zone.as_ref(), started)),
                    app,
                    words,
                    ms,
                ));
            }
        }
        let questions: Vec<String> = {
            let mut query = Self::sql(self.db.prepare("SELECT asked_ms FROM chat_turns"))?;
            let asked = Self::sql(query.query_map([], |r| r.get::<_, i64>(0)))?;
            let mut days = Vec::new();
            for ms in asked {
                days.push(day_key(local_date(self.zone.as_ref(), Self::sql(ms)?)));
            }
            days
        };
        let tx = Self::sql(self.db.unchecked_transaction())?;
        for (day, app, words, ms) in &rows {
            Self::sql(tx.execute(
                "INSERT INTO usage_day (day, dictations, words, speaking_ms) VALUES (?1, 1, ?2, ?3)
                 ON CONFLICT (day) DO UPDATE SET dictations = dictations + 1,
                    words = words + ?2, speaking_ms = speaking_ms + ?3",
                params![day, *words as i64, *ms as i64],
            ))?;
            if let Some(app) = app.as_deref().filter(|a| !a.is_empty()) {
                Self::sql(tx.execute(
                    "INSERT INTO usage_app (day, app, words) VALUES (?1, ?2, ?3)
                     ON CONFLICT (day, app) DO UPDATE SET words = words + ?3",
                    params![day, app, *words as i64],
                ))?;
            }
        }
        for day in &questions {
            Self::sql(tx.execute(
                "INSERT INTO usage_day (day, questions) VALUES (?1, 1)
                 ON CONFLICT (day) DO UPDATE SET questions = questions + 1",
                params![day],
            ))?;
        }
        Self::sql(tx.execute(
            "INSERT INTO usage_meta (key, value) VALUES (?1, '1')",
            params![FILLED],
        ))?;
        Self::sql(tx.commit())?;
        Ok(true)
    }
}
