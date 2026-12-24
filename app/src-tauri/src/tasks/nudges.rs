//! Alerts: the cards shown shortly before a meeting starts or a task is due, and once more at its
//! time (specs/1291-alerts, slice 1). What is planned is decided in `hyperme_core::alerts` and
//! kept in the task store; here is what the app remembers beside it, and the card's words.

use std::collections::HashSet;
use std::sync::{Mutex, MutexGuard, PoisonError};

use hyperme_core::alerts::{self, PlanTime, State};
use hyperme_core::scheduler::Nudge;
use hyperme_platform::task_store::{AlertPlan, Closing};

use super::*;

/// Where "Open Today" on a card goes.
pub const TODAY_LINK: &str = "hyperme://home/today";

/// The alerts of this run of the app, over the store's rows.
pub struct Alerts {
    store: Arc<SqliteTaskStore>,
    /// One plan at a time, so an older one never lands on a newer.
    planning: Mutex<()>,
    kept: Mutex<Kept>,
}

#[derive(Default)]
struct Kept {
    /// The last plan, with the tasks and meetings it was made from: the rows hold no titles, so
    /// with the store failing a card takes its words from here.
    plan: AlertPlan,
    /// Alerts on the screen, or held behind the panel. Their rows stay open until they leave, so
    /// they come back after a crash; until then no plan asks for them again.
    up: HashSet<String>,
    /// Alerts that left, not yet written: with the store failing they still never speak again.
    closings: Vec<Closing>,
    /// The last plan could not reach the store: said once in Diagnostics.
    failing: bool,
}

/// What a plan leaves the app to do.
#[derive(Debug, Default)]
pub struct Planned {
    /// The alerts to come, for the scheduler's timer.
    pub nudges: Vec<Nudge>,
    /// Alerts on the screen or held that no longer apply: their task was done, dropped or moved,
    /// or their meeting was. They leave without a mark (R-16).
    pub gone: Vec<String>,
}

impl Alerts {
    pub fn new(store: Arc<SqliteTaskStore>) -> Self {
        Alerts {
            store,
            planning: Mutex::default(),
            kept: Mutex::default(),
        }
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Plans again from the store, or from the last plan while the store fails.
    pub fn plan(&self, time: &dyn PlanTime) -> Planned {
        let _one = self.planning.lock().unwrap_or_else(PoisonError::into_inner);
        let closings = self.kept().closings.clone();
        let planned = self.store.plan_alerts(&closings, time);
        let now = time.plan_now();
        let mut kept = self.kept();
        match planned {
            Ok(plan) => {
                kept.plan = plan;
                kept.closings.drain(..closings.len());
                kept.failing = false;
            }
            Err(e) => {
                if !std::mem::replace(&mut kept.failing, true) {
                    tracing::warn!("alerts: planned from memory, the task store failed: {e}");
                }
                let plan = &kept.plan;
                let rows = closed(&plan.rows, &kept.closings);
                let wanted = alerts::wanted(&plan.tasks, &plan.meetings, &rows, time);
                kept.plan.rows = alerts::reconcile(&rows, &wanted, now);
            }
        }
        // An alert that left while the store was read is closed here already.
        let rows = closed(&kept.plan.rows, &kept.closings);
        let open = alerts::next(&rows);
        let applies: HashSet<&str> = open.iter().map(|r| r.key.as_str()).collect();
        let gone = (kept.up.iter())
            .filter(|key| !applies.contains(key.as_str()))
            .cloned()
            .collect();
        kept.up.retain(|key| applies.contains(key.as_str()));
        let nudges = open
            .iter()
            .filter(|r| !kept.up.contains(&r.key))
            .map(|r| Nudge {
                id: r.key.clone(),
                at: r.at,
            })
            .collect();
        Planned { nudges, gone }
    }

    /// The card of the alert `key`, as the last plan has it, which is now up; `None` when it was
    /// answered, is up already or has nothing left to say.
    pub fn rise(&self, key: &str, time: &dyn PlanTime) -> Option<crate::pill::AlertView> {
        let mut kept = self.kept();
        let rows = closed(&kept.plan.rows, &kept.closings);
        let open = rows.iter().any(|r| r.key == key && r.state == State::Open);
        if !open || kept.up.contains(key) {
            return None;
        }
        let plan = &kept.plan;
        let card = nudge_card(key, &plan.meetings, &plan.tasks, time.plan_now(), time)?;
        kept.up.insert(key.to_owned());
        Some(card)
    }

    /// The alert `key` left the screen, answered or let go. The next plan writes it.
    pub fn left(&self, key: &str, state: State, now: UtcDateTime) {
        let mut kept = self.kept();
        kept.up.remove(key);
        kept.closings.push((key.to_owned(), state, now));
    }
}

fn closed(rows: &[alerts::Row], closings: &[Closing]) -> Vec<alerts::Row> {
    closings
        .iter()
        .fold(rows.to_vec(), |rows, (key, state, at)| {
            alerts::close(&rows, key, *state, *at)
        })
}

/// The card of the alert `key` at `now`: "Weekly planning in 2 min" with Join, or a task's title
/// with its due time and Open Today. `None` when the meeting or task is gone or has moved.
pub fn nudge_card(
    key: &str,
    meetings: &[sync::Meeting],
    tasks: &[hyperme_core::tasks::Task],
    now: UtcDateTime,
    zone: &dyn Zone,
) -> Option<crate::pill::AlertView> {
    let minutes = |at: UtcDateTime| ((at - now).whole_seconds() + 59).max(60) / 60;
    if let Some(m) = meetings.iter().find(|m| alerts::join_key(m) == key) {
        let join = m.url.as_deref().filter(|u| u.starts_with("https://"));
        return Some(crate::pill::AlertView {
            title: if m.start > now {
                format!("{} in {} min", m.title, minutes(m.start))
            } else {
                format!("{} started at {}", m.title, hhmm(m.start, zone))
            },
            detail: format!("{}–{}", hhmm(m.start, zone), hhmm(m.end, zone)),
            action: if join.is_some() { "Join" } else { "Open Today" }.to_owned(),
            link: Some(join.unwrap_or(TODAY_LINK).to_owned()),
            copy: None,
        });
    }
    let (task, ahead) = tasks
        .iter()
        .filter(|t| t.status == hyperme_core::tasks::Status::Open)
        .find_map(|t| {
            let is = |k: Option<String>| k.as_deref() == Some(key);
            let ahead = is(alerts::ahead_key(t));
            (ahead || is(alerts::on_time_key(t))).then_some((t, ahead))
        })?;
    let due = alerts::due_at(task, zone)?;
    let day = |at: UtcDateTime| at.to_offset(zone.offset_at(at)).date();
    let at = hhmm(due, zone);
    let detail = if ahead {
        format!("Due at {at} · in {} min", minutes(due))
    } else if now - due < time::SignedDuration::MINUTE {
        format!("Due at {at} · now")
    } else if day(due) == day(now) {
        format!("Due at {at}")
    } else {
        let day = day(due);
        let weekday = &day.weekday().to_string()[..3];
        format!("Due {weekday} {}, {at}", day.day())
    };
    Some(crate::pill::AlertView {
        title: task.title.clone(),
        detail,
        action: "Open Today".to_owned(),
        link: Some(TODAY_LINK.to_owned()),
        copy: None,
    })
}

// --- Home's Today (slice 8) -----------------------------------------------------------------
