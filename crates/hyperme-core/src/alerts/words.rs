//! What an alert says (specs/1291-alerts, section 3 and R-10).

use time::{SignedDuration, UtcDateTime};

use super::{Enter, View, ahead_key, due_at, join_key, reminder_key};
use crate::schedule::Zone;
use crate::sync::Meeting;
use crate::tasks::Task;

/// A list names this many, then "and n more".
const NAMED: usize = 2;
/// A title in a list is cut to this many characters, so "and n more" stays on the line.
const NAME: usize = 16;

/// An alert's title and what is under it, one or two lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    pub title: String,
    pub detail: String,
}

/// The words of `view` at `now`: the meeting first and the rest under "Also", or the to-dos.
/// `while_away`: several to-dos that waited for a return ([`super::Say::while_away`]).
pub fn words(view: &View, while_away: bool, now: UtcDateTime, zone: &dyn Zone) -> Words {
    if let Some((first, others)) = view.meetings.split_first() {
        let mut detail = format!("{}–{}", hour(first.start, zone), hour(first.end, zone));
        let others = others.iter().map(|m| cut(&m.title));
        let also: Vec<_> = others
            .chain(view.todos.iter().map(|t| cut(&t.title)))
            .collect();
        if !also.is_empty() {
            detail.push_str(&format!("\nAlso: {}", list(&also)));
        }
        return Words {
            title: meeting_title(first, now, zone),
            detail,
        };
    }
    if let [task] = view.todos[..] {
        return Words {
            title: task.title.clone(),
            detail: todo_detail(task, &view.keys, now, zone),
        };
    }
    let names: Vec<_> = (view.todos.iter())
        .map(|task| {
            let name = cut(&task.title);
            let came = (task.remind.map(|r| r.instant())).or_else(|| due_at(task, zone));
            match came.filter(|_| while_away) {
                Some(came) => format!("{name} {}", moment(came, now, zone)),
                None => name,
            }
        })
        .collect();
    Words {
        title: if while_away {
            "While you were away".to_owned()
        } else {
            format!("{} to-dos", names.len())
        },
        detail: list(&names),
    }
}

/// These to-dos in one line, as an alert names several; one is named whole.
pub fn names(titles: &[String]) -> String {
    match titles {
        [title] => title.clone(),
        titles => list(&titles.iter().map(|title| cut(title)).collect::<Vec<_>>()),
    }
}

/// The moments a Join answers: every one of that meeting the alert shows (R-7). Empty when ↵ opens
/// Today.
pub fn joins(view: &View) -> Vec<String> {
    match view.enter {
        Enter::Join(meeting) => {
            debug_assert!(view.keys.contains(&join_key(meeting)));
            (view.keys.iter())
                .filter(|key| super::is_about(meeting, key))
                .cloned()
                .collect()
        }
        Enter::OpenToday => Vec::new(),
    }
}

fn meeting_title(meeting: &Meeting, now: UtcDateTime, zone: &dyn Zone) -> String {
    if meeting.start > now {
        format!("{} in {} min", meeting.title, minutes(meeting.start, now))
    } else {
        format!("{} started at {}", meeting.title, hour(meeting.start, zone))
    }
}

fn todo_detail(task: &Task, keys: &[String], now: UtcDateTime, zone: &dyn Zone) -> String {
    let shows = |key: Option<String>| key.is_some_and(|key| keys.contains(&key));
    let due = due_at(task, zone);
    let (Some(due), false) = (due, shows(task.remind.map(|r| reminder_key(task.id, &r)))) else {
        return "Back now".to_owned();
    };
    if shows(ahead_key(task)) && due > now {
        format!("Due at {} · in {} min", hour(due, zone), minutes(due, now))
    } else if now - due < SignedDuration::MINUTE {
        format!("Due at {} · now", hour(due, zone))
    } else if date(due, zone) == date(now, zone) {
        format!("Due at {}", hour(due, zone))
    } else {
        format!("Due {}", moment(due, now, zone))
    }
}

/// Whole minutes left, never less than one.
fn minutes(at: UtcDateTime, now: UtcDateTime) -> i64 {
    ((at - now).whole_seconds() + 59).max(60) / 60
}

fn date(at: UtcDateTime, zone: &dyn Zone) -> time::Date {
    at.to_offset(zone.offset_at(at)).date()
}

/// "16:00".
pub fn hour(at: UtcDateTime, zone: &dyn Zone) -> String {
    let t = at.to_offset(zone.offset_at(at)).time();
    format!("{:02}:{:02}", t.hour(), t.minute())
}

/// "16:00", or "Fri 27, 16:00" on another day than `now`.
fn moment(at: UtcDateTime, now: UtcDateTime, zone: &dyn Zone) -> String {
    let day = date(at, zone);
    if day == date(now, zone) {
        return hour(at, zone);
    }
    let weekday = &day.weekday().to_string()[..3];
    format!("{weekday} {}, {}", day.day(), hour(at, zone))
}

/// "Call Ana, Send the budget, and 1 more".
fn list(names: &[String]) -> String {
    let named = names[..names.len().min(NAMED)].join(", ");
    match names.len().saturating_sub(NAMED) {
        0 => named,
        more => format!("{named}, and {more} more"),
    }
}

fn cut(title: &str) -> String {
    if title.chars().count() <= NAME {
        return title.to_owned();
    }
    let start: String = title.chars().take(NAME - 1).collect();
    format!("{}…", start.trim_end())
}
