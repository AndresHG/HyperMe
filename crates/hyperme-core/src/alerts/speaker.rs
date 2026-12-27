//! When the alert shows and goes, and what is let go or marked (specs/1291-alerts, slice 2c). One
//! function decides, from the moments and what is true now, whatever asked; the app only does what
//! it says.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use time::{SignedDuration, UtcDateTime};

use super::view::waits;
use super::{
    Airtime, Call, Conditions, HELD, LEFT_ALONE, May, Place, Row, State, View, close, may_say,
    task_of, view, waiting_todos,
};
use crate::sync::Meeting;
use crate::tasks::Task;

/// No input for this long before an alert rises: nobody is there (R-13).
pub const NOBODY: Duration = Duration::from_secs(120);
/// An alert that rises this soon after a dictation takes clicks only (R-13).
pub const AFTER_DICTATION: Duration = Duration::from_secs(30);
/// How often the time since the last input is read, while an alert waits for someone (R-70). Also
/// how soon a show the panel refused is tried again.
pub const LOOK_AGAIN: Duration = Duration::from_secs(10);
/// The morning card holds the to-dos back for this long after it could rise, and no longer (R-12).
pub const CARD_LATE: Duration = Duration::from_secs(60);

/// How long ago somebody last touched the Mac, and how long ago with a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Input {
    pub any: Duration,
    pub key: Duration,
}

/// What is true now, for [`Speaker::say`].
#[derive(Debug, Clone, Copy)]
pub struct Now {
    pub conditions: Conditions,
    pub at: UtcDateTime,
    pub instant: Instant,
    pub input: Input,
}

/// What to do now.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Say<'a> {
    /// These had their time on screen: written down as let go.
    pub let_go: Vec<String>,
    /// The alert to have on screen; with `None` one that is up goes.
    pub alert: Option<View<'a>>,
    /// Every to-do of the morning card on screen was let go, or answered: it goes (R-12).
    pub over: bool,
    /// It holds no keys (R-13).
    pub clicks: bool,
    /// Several to-dos, and one of them came while the user was away (R-10).
    pub while_away: bool,
    /// Moments that wait unseen, or were let go: each lights the mark.
    pub mark: Vec<String>,
    /// Moments whose mark goes: answered, or they no longer apply.
    pub unmark: Vec<String>,
    /// Ask again after this, if nothing else asks before.
    pub again: Option<Duration>,
}

/// What the alert remembers beside the moments, in memory only.
#[derive(Debug, Default)]
pub struct Speaker {
    air: Airtime,
    /// The alert on screen rose with nobody there, at this moment, and nobody has come since.
    alone_since: Option<Instant>,
    /// The alert on screen takes clicks only.
    clicks: bool,
    /// The morning card is up, with to-dos: these fields are about it.
    card: bool,
    /// Since when the morning card that is due could have risen.
    card_due: Option<Instant>,
    dictating: bool,
    dictated: Option<Instant>,
    away: bool,
    /// When the user was last back; `None` before the first look, which counts as a return.
    back: Option<UtcDateTime>,
    /// The to-dos are up in a call because one had waited its hour: they stay until they have left
    /// (R-60).
    hour_over: bool,
    /// What the alert showed last, until something else than the quick panel takes its place; and
    /// the to-dos only a call holds.
    shown: Vec<String>,
    marked: HashSet<String>,
}

impl Speaker {
    /// What to do now. `up` are the moments of the alert on screen, or of the morning card
    /// ([`Place::Morning`]), which is the to-dos' alert (R-12); empty with none. Called again
    /// right after an alert was shown or changed, its time on screen starts there.
    pub fn say<'a>(
        &mut self,
        rows: &[Row],
        tasks: &'a [Task],
        meetings: &'a [Meeting],
        up: &[String],
        now: &Now,
    ) -> Say<'a> {
        let card = now.conditions.place == Place::Morning && !up.is_empty();
        let rose = card && !self.card;
        self.card = card;
        let late = self.card_late(now, up);
        let conditions = &Conditions {
            morning_due: now.conditions.morning_due && late != Some(Duration::ZERO),
            ..now.conditions
        };
        if conditions.away {
            self.away = true;
        } else if std::mem::take(&mut self.away) || self.back.is_none() {
            self.back = Some(now.at);
        }
        if self.dictating && !conditions.busy {
            self.dictated = Some(now.instant);
        }
        self.dictating = conditions.busy;
        let after_dictation = conditions.busy
            || (self.dictated).is_some_and(|end| now.instant - end < AFTER_DICTATION);

        if up.is_empty() || rose {
            // What a new alert starts with, should one rise now, or the card that just did.
            self.alone_since = (now.input.any >= NOBODY).then_some(now.instant);
            self.clicks = self.alone_since.is_some() || after_dictation;
        }
        if up.is_empty() {
            if !conditions.panel_open {
                self.shown.clear();
            }
        } else {
            self.shown = up.to_vec();
            self.clicks |= conditions.busy;
        }
        let mut runs_from = now.instant;
        if let Some(rose) = self.alone_since.filter(|_| !up.is_empty()) {
            let alone = now.instant - rose;
            if now.input.any < alone {
                // Someone came. A key among the first input went to their own app, and so does
                // every one after it.
                self.alone_since = None;
                self.clicks = now.input.key < alone || after_dictation;
                runs_from = now.instant - now.input.any;
            }
        }
        let held = conditions.away || conditions.busy || conditions.dragging || conditions.choosing;
        let runs = !held && self.alone_since.is_none();
        self.air.run(if runs { up } else { &[] }, runs_from);
        let let_go = self.air.used_up(now.instant);
        let mut rows = rows.to_vec();
        for key in &let_go {
            // Let go silences nothing else, whatever the lead.
            rows = close(&rows, key, State::LetGo, now.at, SignedDuration::ZERO);
        }
        self.air.keep_open(&rows);

        // An alert has the card's place, and names none of its to-dos.
        let of_alert = if card { &[] } else { up };
        let held = self.held_by_call(&rows, of_alert, now);
        let without_call = Conditions {
            call: Call::No,
            ..*conditions
        };
        let conditions = if held.is_some() {
            conditions
        } else {
            &without_call
        };
        if held.is_some() && may_say(&without_call) == May::Everything {
            let todos = waiting_todos(&rows, now.at);
            self.shown.retain(|key| !todos.contains(key));
            self.shown.extend(todos);
        }
        let alert = view(
            &rows,
            tasks,
            meetings,
            of_alert,
            may_say(conditions),
            now.at,
        );
        let waiting = view(&rows, tasks, meetings, &[], May::Everything, now.at)
            .map(|v| v.keys)
            .unwrap_or_default();
        let on_card = |key: &String| card && up.contains(key);
        let on_screen =
            |key: &String| on_card(key) || alert.as_ref().is_some_and(|v| v.keys.contains(key));
        // Marked while it waited, and no longer open: one let go keeps its mark.
        let mut unmark = Vec::new();
        self.marked.retain(|key| {
            let state = rows.iter().find(|r| r.key == *key).map(|r| r.state);
            if matches!(state, None | Some(State::Answered)) {
                unmark.push(key.clone());
            }
            state == Some(State::Open)
        });
        let mut mark = let_go.clone();
        for key in waiting.iter().filter(|key| !on_screen(key)) {
            if self.marked.insert(key.clone()) {
                mark.push(key.clone());
            }
        }
        // A to-do or a meeting has one mark, whichever of its moments waits.
        unmark.retain(|key| !(self.marked.iter().chain(&mark)).any(|k| about(k) == about(key)));

        let shows = alert
            .as_ref()
            .map(|v| v.keys.as_slice())
            .unwrap_or(if card { up } else { &[] });
        let again = if shows.is_empty() {
            // What Hyper is about to show may come to nothing, and then nothing else asks.
            let held = conditions.working && !conditions.away && !waiting.is_empty();
            held.then_some(LOOK_AGAIN).or_else(|| {
                // Behind a card or a Draft: when it will have been left alone long enough (R-6),
                // which is also when a morning card that does not rise starts to be late. Behind
                // that card: when it is (R-12).
                let (left, then) =
                    left_alone(conditions).or(late.map(|left| (left, *conditions)))?;
                let then = Conditions {
                    morning_due: false,
                    ..then
                };
                view(&rows, tasks, meetings, up, may_say(&then), now.at)?;
                Some(left)
            })
        } else if up.is_empty() || self.alone_since.is_some() {
            Some(LOOK_AGAIN)
        } else {
            let end = self.air.next_end();
            end.map(|end| end.saturating_duration_since(now.instant))
        };
        // The sensor says nothing when a use of the microphone has lasted enough to be a call.
        let soon = match now.conditions.call {
            Call::Soon(left) if alert.as_ref().is_some_and(|v| !v.todos.is_empty()) => Some(left),
            _ => None,
        };
        let again = [again, held, soon].into_iter().flatten().min();
        let open = |key: &String| (rows.iter()).any(|r| r.key == *key && r.state == State::Open);
        let over = card && !up.iter().any(open);
        let while_away = alert.as_ref().is_some_and(|v| {
            v.todos.len() > 1
                && rows.iter().any(|r| {
                    task_of(&r.key).is_some()
                        && v.keys.contains(&r.key)
                        && self.back.is_some_and(|back| r.at < back)
                })
        });
        Say {
            let_go,
            clicks: self.clicks,
            while_away,
            alert,
            over,
            mark,
            unmark,
            again,
        }
    }

    /// How much longer a call may hold the to-dos that wait; `None` when it holds none: there is
    /// no call, or one of them has waited its hour, and then they all show (R-60). `up`: the
    /// moments of the alert on screen.
    fn held_by_call(&mut self, rows: &[Row], up: &[String], now: &Now) -> Option<Duration> {
        let was_over = std::mem::take(&mut self.hour_over);
        let Call::On(lasted) = now.conditions.call else {
            return None;
        };
        let todos: Vec<&Row> = (rows.iter())
            .filter(|r| waits(r, now.at) && task_of(&r.key).is_some())
            .collect();
        // From the later of the moment and the start of the call, each on its own clock.
        let waited = (todos.iter())
            .map(|r| (now.at - r.at).unsigned_abs().min(lasted))
            .max()?;
        let is_up = |row: &&Row| up.iter().any(|key| task_of(key) == task_of(&row.key));
        self.hour_over = waited >= HELD || (was_over && todos.iter().any(is_up));
        (!self.hour_over).then(|| HELD - waited)
    }

    /// How much longer the morning card may hold the to-dos back; `None` while it could not rise,
    /// or is not due.
    fn card_late(&mut self, now: &Now, up: &[String]) -> Option<Duration> {
        let c = &now.conditions;
        // A card left alone gives way, so it does not count as in the place (R-6).
        let free = match c.place {
            Place::Free => true,
            Place::Card { untouched } => untouched >= LEFT_ALONE,
            Place::Morning | Place::Draft { .. } => false,
        };
        if !c.morning_due || c.away || c.paused {
            self.card_due = None;
        } else if up.is_empty() && !c.busy && !c.dragging && !c.panel_open && free {
            self.card_due.get_or_insert(now.instant);
        }
        let waited = now.instant.saturating_duration_since(self.card_due?);
        Some(CARD_LATE.saturating_sub(waited))
    }

    /// What the alert shows, or showed until the quick panel took its place, and the to-dos only a call
    /// holds.
    pub fn shown(&self) -> &[String] {
        &self.shown
    }

    /// The user looks at Today: what was [`Speaker::shown`] when they asked for it, or is now with
    /// `None`, is let go (R-9). The caller writes it down.
    pub fn looked(&mut self, asked: Option<Vec<String>>) -> Vec<String> {
        let Some(asked) = asked else {
            return std::mem::take(&mut self.shown);
        };
        self.shown.retain(|key| !asked.contains(key));
        asked
    }
}

/// How long until the card or the Draft on screen gives way, and what is true then. `None` when
/// time alone does not make it.
fn left_alone(now: &Conditions) -> Option<(Duration, Conditions)> {
    let mut alone = *now;
    let (Place::Card { untouched } | Place::Draft { untouched, .. }) = &mut alone.place else {
        return None;
    };
    let left = LEFT_ALONE
        .checked_sub(*untouched)
        .filter(|left| !left.is_zero())?;
    *untouched = LEFT_ALONE;
    Some((left, alone))
}

/// What a mark is about: the to-do, or the meeting, whichever of its moments it is (#1532).
pub fn about(key: &str) -> String {
    if let Some(task) = task_of(key) {
        return format!("task:{task}");
    }
    let mut parts = key.splitn(4, ':');
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some("meeting"), Some(start), Some("join"), Some(event)) => {
            format!("meeting:{start}:{event}")
        }
        // `calendar:<minutes>:<event>`.
        (Some("meeting"), Some(start), Some("calendar"), Some(rest)) => {
            let event = rest.split_once(':').map_or(rest, |(_, event)| event);
            format!("meeting:{start}:{event}")
        }
        _ => key.to_owned(),
    }
}
