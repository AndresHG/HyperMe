//! Home → Insights (specs/235-insights): one command returns every number on the page, read
//! from the daily totals, the task store's day log and this week's history (R-15). Computed on
//! the Mac; nothing leaves it. Behind the 0.2 preview switch: with it off, the command refuses.

use hyperme_core::usage::{CommandOutcome, GridDay, Insights};
use serde::Serialize;
use tauri::AppHandle;

/// One command outcome and how many ended with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct OutcomeCount {
    /// The Commands page's word for it (spec 27, R-28).
    pub label: String,
    pub week: u64,
    pub all: u64,
}

/// One cell of the activity grid. `day` is `YYYY-MM-DD`, local.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct InsightsDay {
    pub day: String,
    pub words: u64,
    pub commands: u64,
    pub top_app: Option<String>,
}

/// One of the top apps, by words over the last 30 days.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct AppWords {
    pub app: String,
    pub words: u64,
}

/// Every number on the Insights page (R-8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct InsightsView {
    pub words_week: u64,
    pub words_all: u64,
    pub seconds_saved_week: i64,
    pub seconds_saved_all: i64,
    /// Words a minute over the last 30 days; absent under 200 words (R-11).
    pub speaking_speed: Option<u32>,
    pub streak_current: u32,
    pub streak_longest: u32,
    /// 26 weeks, Monday first, oldest first.
    pub grid: Vec<InsightsDay>,
    /// Totals reach back before this page of the grid.
    pub earlier: bool,
    /// The six outcomes, in the Commands page's order.
    pub outcomes: Vec<OutcomeCount>,
    pub questions_week: u64,
    pub questions_all: u64,
    pub tasks_week: u64,
    pub tasks_all: u64,
    pub replacements_week: u64,
    pub cleanup_words_week: u64,
    pub top_apps: Vec<AppWords>,
}

fn day_text(day: time::Date) -> String {
    format!(
        "{:04}-{:02}-{:02}",
        day.year(),
        u8::from(day.month()),
        day.day()
    )
}

impl From<Insights> for InsightsView {
    fn from(i: Insights) -> Self {
        InsightsView {
            words_week: i.words_week,
            words_all: i.words_all,
            seconds_saved_week: i.seconds_saved_week,
            seconds_saved_all: i.seconds_saved_all,
            speaking_speed: i.speaking_speed,
            streak_current: i.streak.current,
            streak_longest: i.streak.longest,
            grid: i
                .grid
                .into_iter()
                .map(
                    |GridDay {
                         day,
                         words,
                         commands,
                         top_app,
                     }| InsightsDay {
                        day: day_text(day),
                        words,
                        commands,
                        top_app,
                    },
                )
                .collect(),
            earlier: i.earlier,
            outcomes: CommandOutcome::ALL
                .iter()
                .map(|o| OutcomeCount {
                    label: o.label().to_owned(),
                    week: i.commands_week[o.index()],
                    all: i.commands_all[o.index()],
                })
                .collect(),
            questions_week: i.questions_week,
            questions_all: i.questions_all,
            tasks_week: i.tasks_week,
            tasks_all: i.tasks_all,
            replacements_week: i.replacements_week,
            cleanup_words_week: i.cleanup_words_week,
            top_apps: i
                .top_apps
                .into_iter()
                .map(|(app, words)| AppWords { app, words })
                .collect(),
        }
    }
}

/// Insights refuses with the 0.2 preview off, or with no config.
fn gate(config: Option<&hyperme_core::config::Config>) -> Result<(), String> {
    if hyperme_core::preview::v0_2_or_off(config) {
        Ok(())
    } else {
        Err("Insights is part of the 0.2 preview".to_owned())
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Every number on the Insights page (R-15). `page` 0 is the grid's last 26 weeks, 1 the 26
/// before, and so on. Every boundary is a local date in the Mac's zone, read here.
#[tauri::command(async)]
#[specta::specta]
pub fn insights(app: AppHandle, page: u32) -> Result<InsightsView, String> {
    // Spec 182: a span per read, with its time, beside the dictations' traces.
    let span = tracing::info_span!("insights", page, elapsed_ms = tracing::field::Empty);
    let _entered = span.enter();
    let started = std::time::Instant::now();
    gate(crate::runtime::config(&app).ok().as_deref())?;
    let now = now_ms();
    let today = {
        use hyperme_core::schedule::Zone;
        let at = time::UtcDateTime::from_unix_timestamp_nanos(i128::from(now) * 1_000_000)
            .map_err(|e| e.to_string())?;
        at.to_offset(hyperme_platform::presence::MacClock.offset_at(at))
            .date()
    };
    // Daily tasks may be off or their store unreadable: then no tasks are counted (R-12).
    let tasks =
        crate::tasks::done_totals(&app, hyperme_core::usage::week_start(today)).unwrap_or((0, 0));
    let read = crate::runtime::with_history(&app, |h| h.insights(page, now, tasks))
        .map(InsightsView::from);
    span.record("elapsed_ms", started.elapsed().as_millis() as u64);
    read
}

#[cfg(test)]
mod tests {
    use super::*;
    use hyperme_core::usage::{HistoryWeek, UsageDay, insights};
    use time::{Date, Month};

    /// AC-6a (R-8): the six outcomes keep the Commands page's words and order, with their
    /// counts; dates go to the page as local `YYYY-MM-DD`.
    #[test]
    fn the_view_names_six_outcomes_and_local_dates() {
        let today = Date::from_calendar_date(2026, Month::November, 29).unwrap();
        let day = UsageDay {
            day: today,
            dictations: 1,
            words: 10,
            speaking_ms: 3000,
            replacements: 0,
            cleanup_words: 0,
            commands: [1, 2, 3, 4, 5, 6],
            questions: 0,
        };
        let view = InsightsView::from(insights(
            &[day],
            today,
            0,
            HistoryWeek::default(),
            vec![],
            &[],
            (0, 0),
        ));
        let labels: Vec<(&str, u64)> = view
            .outcomes
            .iter()
            .map(|o| (o.label.as_str(), o.all))
            .collect();
        assert_eq!(
            labels,
            [
                ("Done", 1),
                ("Confirmed", 2),
                ("Dropped", 3),
                ("Undone", 4),
                ("Failed", 5),
                ("Took too long", 6)
            ]
        );
        assert_eq!(view.grid.last().unwrap().day, "2026-11-29");
        assert_eq!(view.grid.last().unwrap().commands, 21);
    }

    /// R-12: with the 0.2 preview off, or no config, the command refuses.
    #[test]
    fn insights_refuse_without_the_preview() {
        let off = hyperme_core::config::Config::default();
        assert!(gate(Some(&off)).is_err());
        assert!(gate(None).is_err());
        let mut on = off.clone();
        on.preview.v0_2 = true;
        assert!(gate(Some(&on)).is_ok());
    }
}
