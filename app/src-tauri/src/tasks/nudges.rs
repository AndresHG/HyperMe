//! Alerts: what Hyper says on its own of a to-do or a meeting (specs/1291-alerts). What is planned,
//! when it shows and its words are decided in `hyperme_core::alerts`; the moments are kept in the
//! task store. Here is what the app remembers beside them.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use hyperme_core::alerts::{self, Call, Calls, Conditions, Enter, Input, PlanTime, Speaker, State};
use hyperme_core::call_sense::{At, Reading};
use hyperme_core::scheduler::Nudge;
use hyperme_platform::store_lock;
use hyperme_platform::task_store::AlertPlan;

use super::it::It;
use super::*;
use crate::pill::{AlertUp, AlertView, LaterView};

/// Where "Open Today" on a card goes.
pub const TODAY_LINK: &str = "hyperme://home/today";

/// How long Today may take to show once opened ([`Alerts::asks_when`]).
const ASKS_FOR: Duration = Duration::from_secs(10);

/// How long a press that opens Today counts ([`Alerts::opens`]). Longer than a slow Mac takes to
/// show Home: after it, an alert that rose meanwhile would be let go.
const OPENS_FOR: Duration = Duration::from_secs(60);

/// The alerts of this run of the app, over the store's rows.
pub struct Alerts {
    store: Arc<SqliteTaskStore>,
    /// One plan or answer at a time, so an older plan never lands on a newer one or an answer.
    planning: Mutex<()>,
    kept: Mutex<Kept>,
    /// When the pause of the alerts ends, or ended with nobody told yet (R-61). No other lock is
    /// taken while it is held.
    paused_until: Mutex<Option<UtcDateTime>>,
    /// Who uses the microphone, as last heard (R-60). No other lock is taken while it is held.
    calls: Mutex<Calls>,
}

#[derive(Default)]
struct Kept {
    /// The last plan, with the tasks and meetings it was made from: the rows hold no titles, so
    /// with the store failing an alert takes its words from here.
    plan: AlertPlan,
    speaker: Speaker,
    /// The last plan could not reach the store: said once in Diagnostics.
    failing: bool,
    /// When Today was opened to ask when the alert's to-dos come back (R-25), until it shows.
    asks_when: Option<Instant>,
    /// When the user asked for Today and what was up then, until it shows.
    opening: Option<(Instant, Vec<String>)>,
    /// When [`Alerts::came_back`] was last asked, Unix ms.
    asked_ms: Option<i64>,
    it: It,
}

/// What the app does now about the alert ([`Alerts::say`]).
#[derive(Debug)]
pub struct Said {
    /// These had their time: [`Alerts::left`] as let go.
    pub let_go: Vec<String>,
    /// The card to have on screen, and what it is about; `None` for none.
    pub alert: Option<(AlertView, AlertUp)>,
    /// The morning card on screen had its time as the to-dos' alert, and goes (R-12).
    pub over: bool,
    /// What is up holds no keys (R-13).
    pub clicks: bool,
    pub mark: Vec<String>,
    pub unmark: Vec<String>,
    /// Ask again after this.
    pub again: Option<Duration>,
}

impl Alerts {
    pub fn new(store: Arc<SqliteTaskStore>) -> Self {
        // A restart does not end a pause (R-61); one that cannot be read never silences.
        let paused_until = store.pause_until().unwrap_or_else(|e| {
            tracing::warn!("alerts: no pause, the task store failed: {e}");
            None
        });
        Alerts {
            store,
            planning: Mutex::default(),
            kept: Mutex::default(),
            paused_until: Mutex::new(paused_until),
            calls: Mutex::default(),
        }
    }

    fn until(&self) -> MutexGuard<'_, Option<UtcDateTime>> {
        (self.paused_until.lock()).unwrap_or_else(PoisonError::into_inner)
    }

    /// Pauses every alert until `until`, after a restart too; a time already reached ends a pause.
    pub fn pause(&self, until: UtcDateTime) {
        *self.until() = Some(until);
        self.keep_pause(Some(until));
    }

    /// The menu's line was pressed as "Resume alerts" (`resume`), which only ever ends a pause, or
    /// as "Pause alerts for 1 hour": when the pause it started ends. By what the line said, not by
    /// the time of the click, which may come just after the pause ended.
    pub fn pressed(&self, resume: bool, now: UtcDateTime) -> Option<UtcDateTime> {
        if resume {
            if self.paused(now).is_some() {
                self.pause(now);
            }
            return None;
        }
        let until = now + alerts::PAUSE;
        self.pause(until);
        Some(until)
    }

    /// When the pause that runs at `now` ends; `None` with none running.
    pub fn paused(&self, now: UtcDateTime) -> Option<UtcDateTime> {
        self.until().filter(|until| alerts::paused(*until, now))
    }

    /// Whether a pause ended since this was last asked, at its hour or by Resume.
    pub fn pause_over(&self, now: UtcDateTime) -> bool {
        let over = (self.until())
            .take_if(|until| !alerts::paused(*until, now))
            .is_some();
        if over {
            self.keep_pause(None);
        }
        over
    }

    /// Kept or not, the pause of this run is what it is; a restart then reads the one before.
    fn keep_pause(&self, until: Option<UtcDateTime>) {
        if let Err(e) = self.store.set_pause(until) {
            tracing::warn!("alerts: a restart will not know of the pause: {e}");
        }
    }

    fn calls(&self) -> MutexGuard<'_, Calls> {
        self.calls.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The sensor's `reading`, at `now` on its clock. True when it says something new of a call.
    pub fn hear(&self, reading: &Reading, now: At) -> bool {
        self.calls().hear(reading, now)
    }

    /// HyperMe records a meeting since then, or none any more. True when that is news.
    pub fn record(&self, since: Option<At>, now: At) -> bool {
        self.calls().record(since, now)
    }

    /// Whether the user is in a call at `now`, on the sensor's clock.
    pub fn call(&self, now: At) -> Call {
        self.calls().at(now)
    }

    #[cfg(test)]
    pub(super) fn planning_is_free(&self) -> bool {
        self.planning.try_lock().is_ok()
    }

    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Plans again from the store, or from the last plan while the store fails. Returns when what
    /// waits changes by itself: each moment that comes, or has nothing more to say.
    pub fn plan(&self, time: &dyn PlanTime) -> Vec<Nudge> {
        let _one = store_lock::lock(&self.planning);
        let planned = self.store.plan_alerts(time);
        let now = time.plan_now();
        let mut kept = self.kept();
        match planned {
            Ok(plan) => {
                kept.plan = plan;
                kept.failing = false;
            }
            Err(e) => {
                if !std::mem::replace(&mut kept.failing, true) {
                    tracing::warn!("alerts: planned from memory, the task store failed: {e}");
                }
                alerts::follow_zone(&mut kept.plan.tasks, now, time);
                let plan = &kept.plan;
                let rules = self.store.alert_rules();
                let wanted = alerts::wanted(&plan.tasks, &plan.meetings, &plan.rows, time, &rules);
                kept.plan.rows = alerts::reconcile(&plan.rows, &wanted, now);
            }
        }
        alerts::next(&kept.plan.rows)
            .into_iter()
            .flat_map(|row| {
                [Some(row.at), row.until]
                    .into_iter()
                    .flatten()
                    .filter(|at| *at > now)
                    .map(|at| Nudge {
                        id: row.key.clone(),
                        at,
                    })
            })
            .collect()
    }

    /// Whether a put-off to-do of the last plan came back since this was last asked
    /// (specs/1291-alerts, R-33). The first time nothing did: the lists are not read yet.
    pub fn came_back(&self, now: UtcDateTime) -> bool {
        let now_ms = ms(now);
        let mut kept = self.kept();
        let since = kept.asked_ms.replace(now_ms).unwrap_or(now_ms);
        let mut reminders = kept.plan.tasks.iter().filter_map(|t| t.remind);
        reminders.any(|r| r.is_ahead(since) && !r.is_ahead(now_ms))
    }

    /// What the alert should be now, with `up` the moments of the one on screen. `own_card`: that is
    /// an alert's own card, and not the morning card, which draws more to-dos than have a moment, so
    /// it is not what "it" means (R-42). `rules`: what the choices of Later, while they are open
    /// ([`Conditions::choosing`]), count days by.
    pub fn say(
        &self,
        up: &[String],
        own_card: bool,
        conditions: Conditions,
        input: Input,
        time: &dyn PlanTime,
        rules: &DayRules,
    ) -> Said {
        let mut kept = self.kept();
        let Kept {
            plan, speaker, it, ..
        } = &mut *kept;
        let at = time.plan_now();
        let own = if own_card { up } else { &[] };
        let todos = own.iter().filter_map(|key| alerts::task_of(key)).collect();
        it.alert(todos, ms(at));
        let now = alerts::Now {
            conditions,
            at,
            instant: Instant::now(),
            input,
        };
        let said = speaker.say(&plan.rows, &plan.tasks, &plan.meetings, up, &now);
        let alert = said.alert.map(|view| {
            let words = alerts::words(&view, said.while_away, at, time);
            let join = match view.enter {
                Enter::Join(meeting) => alerts::join_link(meeting),
                Enter::OpenToday => None,
            };
            let ahead = alerts::only_ahead(&view);
            let todos: Vec<_> = view.todos.iter().map(|task| task.id).collect();
            let later = (!todos.is_empty()).then(|| LaterView {
                todos: todos.clone(),
                choices: if conditions.choosing {
                    let due = ahead.and_then(|task| alerts::due_at(task, time));
                    alert_choices(due.map(|due| alerts::hour(due, time)), at, time, rules)
                } else {
                    Vec::new()
                },
            });
            let card = AlertView {
                title: words.title,
                detail: words.detail,
                action: if join.is_some() { "Join" } else { "Open Today" }.to_owned(),
                link: Some(join.unwrap_or(TODAY_LINK).to_owned()),
                copy: None,
                later,
            };
            let up = AlertUp {
                joins: join.map(|_| alerts::joins(&view)),
                ahead: ahead.and_then(alerts::ahead_key),
                keys: view.keys,
                clicks: said.clicks,
                todos,
                choosing: None,
                by_hand: false,
                changed: false,
            };
            (card, up)
        });
        Said {
            let_go: said.let_go,
            alert,
            over: said.over,
            clicks: said.clicks,
            mark: said.mark,
            unmark: said.unmark,
            again: said.again,
        }
    }

    /// What "it" may mean among the `open` to-dos, in a reminder said at `now` (R-42).
    pub fn it(&self, now: UtcDateTime, open: &[TaskId]) -> Vec<TaskId> {
        self.kept().it.means(ms(now), open)
    }

    /// A voice command added or changed `ids` (R-42).
    pub fn wrote_by_voice(&self, ids: &[TaskId], now: UtcDateTime) {
        self.kept().it.wrote(ids, ms(now));
    }

    /// The to-dos' moments that wait now, for the morning card (R-12).
    pub fn waiting_todos(&self, now: UtcDateTime) -> Vec<String> {
        alerts::waiting_todos(&self.kept().plan.rows, now)
    }

    /// The moments `keys` were answered or let go: written down now.
    pub fn left(&self, keys: &[String], state: State, now: UtcDateTime) {
        let _one = store_lock::lock(&self.planning);
        let lead = self.store.alert_rules().lead();
        {
            let mut kept = self.kept();
            for key in keys {
                kept.plan.rows = alerts::close(&kept.plan.rows, key, state, now, lead);
            }
        }
        for key in keys {
            self.store.close_alert(key, state, now);
        }
    }

    /// Today opens now to ask when the alert's to-dos come back: that look at it lets nothing go
    /// (R-25).
    pub fn asks_when(&self) {
        self.kept().asks_when = Some(Instant::now());
    }

    /// The user asked for Today: the look that follows, once it is on screen, lets go only of what
    /// is up now (R-9).
    pub fn opens(&self) {
        let mut kept = self.kept();
        kept.opening = Some((Instant::now(), kept.speaker.shown().to_vec()));
    }

    /// Today is on screen, opened by the user: what the alert showed when they asked for it is let go
    /// (R-9); with no [`Alerts::opens`] before, as from Home's own sidebar, what it shows now. Returns
    /// whether any was.
    pub fn looked(&self, now: UtcDateTime) -> bool {
        let shown = {
            let mut kept = self.kept();
            let asks = kept.asks_when.take();
            let opening = kept.opening.take();
            if asks.is_some_and(|at| at.elapsed() < ASKS_FOR) {
                return false;
            }
            let opening = opening.filter(|(at, _)| at.elapsed() < OPENS_FOR);
            kept.speaker.looked(opening.map(|(_, up)| up))
        };
        self.left(&shown, State::LetGo, now);
        !shown.is_empty()
    }
}

// --- Home's Today (slice 8) -----------------------------------------------------------------
