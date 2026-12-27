//! What an alert shows (specs/1291-alerts, slice 2). An alert has no state of its own: it is every
//! moment that waits and may be said now, worked out again whenever something changes.

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use time::UtcDateTime;

use super::{
    Call, Row, State, ahead_key, is_about, join_key, next, on_time_key, reminder_key, task_of,
};
use crate::sync::Meeting;
use crate::tasks::{Status, Task};

/// A moment has this long on screen, with someone there, before it is let go (R-9).
pub const ON_SCREEN: Duration = Duration::from_secs(60);
/// A card or a Draft nobody touched for this long gives way (R-6).
pub const LEFT_ALONE: Duration = Duration::from_secs(120);

/// What holds the place an alert rises in. `untouched` is the time since the last key, click or
/// pointer on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Place {
    /// Nothing, or an alert.
    #[default]
    Free,
    /// The morning card, which lists the to-dos itself (R-12).
    Morning,
    /// Any other card but a Draft: an answer, a preview, an edited text.
    Card { untouched: Duration },
    Draft {
        untouched: Duration,
        /// Its Edit form is open.
        editing: bool,
    },
}

/// What is true now, for [`may_say`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Conditions {
    /// The Mac is asleep or locked, or its display is off.
    pub away: bool,
    /// The user paused the alerts (R-61).
    pub paused: bool,
    pub panel_open: bool,
    /// Hyper works on something the user asked for.
    pub working: bool,
    /// The user dictates.
    pub busy: bool,
    /// The user drags Hyper: held as while dictating, but its end leaves an alert its keys (R-13).
    pub dragging: bool,
    /// The choices of Later are open in the alert that is up (R-24).
    pub choosing: bool,
    /// The morning card is about to rise, or waits under an alert that took its place.
    pub morning_due: bool,
    /// A Draft is parked, whatever stands in its place now, the alert itself too.
    pub draft_parked: bool,
    /// A call holds the to-dos back (R-60).
    pub call: Call,
    pub place: Place,
}

/// What Hyper may say now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum May {
    Everything,
    /// To-dos keep waiting.
    Meetings,
    /// So do the calendar's reminders: only a meeting's join passes a Draft.
    Joins,
    /// An alert that is up stays, and nothing joins it.
    WhatIsUp,
    Nothing,
}

/// What ↵ does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enter<'a> {
    Join(&'a Meeting),
    OpenToday,
}

/// One alert: everything it shows, each to-do and each meeting once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View<'a> {
    /// The one ↵ joins first, or else the next to start; then by their start (R-10).
    pub meetings: Vec<&'a Meeting>,
    /// By their due time, and one put off by when it came back.
    pub todos: Vec<&'a Task>,
    /// The moments shown. Esc, Close and Open Today answer these; a Join, only its meeting's
    /// [`join_key`]; Later, none (R-7).
    pub keys: Vec<String>,
    pub enter: Enter<'a>,
}

/// The to-do of a view that shows no other, and only its alert ahead: Later then offers its own time
/// first, which lets that moment go and leaves the one at its time (R-20).
pub fn only_ahead<'a>(view: &View<'a>) -> Option<&'a Task> {
    let [task] = view.todos[..] else {
        return None;
    };
    let ahead = ahead_key(task)?;
    (view.keys.iter())
        .filter(|key| task_of(key) == Some(task.id))
        .all(|key| *key == ahead)
        .then_some(task)
}

/// The link Join opens: only a web address over https.
pub fn join_link(meeting: &Meeting) -> Option<&str> {
    meeting.url.as_deref().filter(|u| u.starts_with("https://"))
}

/// What Hyper may say while `now` is true (R-6, R-12, R-60).
pub fn may_say(now: &Conditions) -> May {
    if now.away || now.paused || now.panel_open || now.working {
        return May::Nothing;
    }
    if now.busy || now.dragging || now.choosing {
        return May::WhatIsUp;
    }
    let draft = now.draft_parked || matches!(now.place, Place::Draft { .. });
    let waiting_below = now.morning_due || now.draft_parked;
    let to_dos_held = match now.place {
        Place::Free => waiting_below,
        Place::Morning => true,
        Place::Card { untouched } if untouched >= LEFT_ALONE => waiting_below,
        Place::Draft { untouched, editing } if untouched >= LEFT_ALONE && !editing => true,
        Place::Card { .. } | Place::Draft { .. } => return May::Nothing,
    };
    let in_call = matches!(now.call, Call::On(_));
    match (to_dos_held || in_call, draft) {
        (false, _) => May::Everything,
        (true, false) => May::Meetings,
        (true, true) => May::Joins,
    }
}

/// The alert to show at `now`, or `None`. `up` are the moments of the one on screen.
pub fn view<'a>(
    rows: &[Row],
    tasks: &'a [Task],
    meetings: &'a [Meeting],
    up: &[String],
    may: May,
    now: UtcDateTime,
) -> Option<View<'a>> {
    if may == May::Nothing {
        return None;
    }
    let up_todos: HashSet<_> = up.iter().filter_map(|key| task_of(key)).collect();
    // Each to-do with the time it is named by: when it is due, or when it came back.
    let mut todos: Vec<(UtcDateTime, &Task)> = Vec::new();
    let mut shown = View {
        meetings: Vec::new(),
        todos: Vec::new(),
        keys: Vec::new(),
        enter: Enter::OpenToday,
    };
    // The meetings whose join waits: only these can take ↵ (R-8).
    let mut joining: Vec<&Meeting> = Vec::new();
    for row in next(rows).into_iter().filter(|r| waits(r, now)) {
        let key = Some(row.key.as_str());
        if let Some(meeting) = meetings.iter().find(|m| is_about(m, &row.key)) {
            let joins = row.key == join_key(meeting);
            // By the meeting, not the moment: its time to join may come while it is up.
            if (may == May::Joins && !joins)
                || (may == May::WhatIsUp && !up.iter().any(|key| is_about(meeting, key)))
            {
                continue;
            }
            if joins {
                joining.push(meeting);
            }
            if !shown.meetings.contains(&meeting) {
                shown.meetings.push(meeting);
            }
        } else if let Some(task) = tasks.iter().find(|t| {
            t.status == Status::Open
                && (ahead_key(t).as_deref() == key
                    || on_time_key(t).as_deref() == key
                    || t.remind.map(|r| reminder_key(t.id, &r)).as_deref() == key)
        }) {
            // By the to-do, not the moment: its time may come while it is up.
            if matches!(may, May::Meetings | May::Joins)
                || (may == May::WhatIsUp && !up_todos.contains(&task.id))
            {
                continue;
            }
            if !todos.iter().any(|(_, t)| t.id == task.id) {
                todos.push((row.until.unwrap_or(row.at), task));
            }
        } else {
            continue;
        }
        shown.keys.push(row.key.clone());
    }
    if shown.keys.is_empty() {
        return None;
    }
    shown.meetings.sort_by_key(|m| m.start);
    joining.sort_by_key(|m| m.start);
    // The last to start is the one about to; with two of them ↵ cannot tell which (R-8).
    if let Some((last, before)) = joining.split_last()
        && join_link(last).is_some()
        && before.last().is_none_or(|m| m.start < last.start)
    {
        shown.enter = Enter::Join(last);
    }
    // The next to start, or else the one that started last.
    let first = match shown.enter {
        Enter::Join(meeting) => Some(meeting.start),
        Enter::OpenToday => {
            let mut starts = shown.meetings.iter().map(|m| m.start);
            starts
                .find(|s| *s > now)
                .or(shown.meetings.last().map(|m| m.start))
        }
    };
    if let Some(at) = shown.meetings.iter().position(|m| Some(m.start) == first) {
        shown.meetings[..=at].rotate_right(1);
    }
    todos.sort_by_key(|(at, _)| *at);
    shown.todos = todos.into_iter().map(|(_, task)| task).collect();
    Some(shown)
}

/// Its time has come and it still has something to say.
pub(super) fn waits(row: &Row, now: UtcDateTime) -> bool {
    row.state == State::Open && row.at <= now && row.until.is_none_or(|until| until > now)
}

/// The to-dos' moments that wait at `now`, whatever Hyper may say: those the morning card is the
/// alert of when it rises (R-12).
pub fn waiting_todos(rows: &[Row], now: UtcDateTime) -> Vec<String> {
    next(rows)
        .into_iter()
        .filter(|row| waits(row, now) && task_of(&row.key).is_some())
        .map(|row| row.key.clone())
        .collect()
}

/// When what waits changes by itself: the next moment that comes, or that has nothing left to say.
/// With an alert up its [`Airtime::next_end`] counts too, and with one held, [`LEFT_ALONE`]:
/// [`super::Speaker::say`] asks for both.
pub fn next_change(rows: &[Row], now: UtcDateTime) -> Option<UtcDateTime> {
    rows.iter()
        .filter(|r| r.state == State::Open)
        .flat_map(|r| [Some(r.at), r.until])
        .flatten()
        .filter(|at| *at > now)
        .min()
}

/// How long each moment has been on screen with someone there (R-9). In memory only: after a crash
/// a moment has its whole time again.
#[derive(Debug, Default)]
pub struct Airtime {
    spent: HashMap<String, Duration>,
    /// The moments on screen, and since when.
    running: Option<(Vec<String>, Instant)>,
}

impl Airtime {
    /// The moments whose time runs from `now` on: those the alert shows, or none while it is cut
    /// short, during a dictation, or until someone is there.
    pub fn run(&mut self, keys: &[String], now: Instant) {
        if let Some((running, since)) = self.running.take() {
            for key in running {
                *self.spent.entry(key).or_default() += now.saturating_duration_since(since);
            }
        }
        if !keys.is_empty() {
            self.running = Some((keys.to_vec(), now));
        }
    }

    /// The running moments that have used their time: they are let go.
    pub fn used_up(&self, now: Instant) -> Vec<String> {
        self.ends()
            .filter(|(_, end)| *end <= now)
            .map(|(key, _)| key.to_owned())
            .collect()
    }

    /// When the next running moment will have used its time.
    pub fn next_end(&self) -> Option<Instant> {
        self.ends().map(|(_, end)| end).min()
    }

    /// Each running moment, with when it will have used its time.
    fn ends(&self) -> impl Iterator<Item = (&str, Instant)> {
        self.running.iter().flat_map(|(keys, since)| {
            keys.iter().map(|key| {
                let spent = self.spent.get(key).copied().unwrap_or_default();
                (key.as_str(), *since + ON_SCREEN.saturating_sub(spent))
            })
        })
    }

    /// Forgets the moments that are no longer open: put off to the same hour, one has its whole
    /// time again. After [`Airtime::run`], which adds the time of those that left.
    pub fn keep_open(&mut self, rows: &[Row]) {
        self.spent
            .retain(|key, _| rows.iter().any(|r| r.key == *key && r.state == State::Open));
    }
}
