//! The agent's to-dos (specs/922-hyper-agent, R-14, R-16, R-21): one read of HyperMe's own list, taken
//! from the store before the request runs, so that nothing leaves the Mac to read it. The model gets each
//! open to-do's title, its dates, whether it waits and which service it came from; never its notes, its
//! account or its link. All of them are one source for the check, [`TODOS`], those that mirror a mail or
//! an issue too (R-19).

use futures_util::future::BoxFuture;
use serde_json::{Value, json};
use time::{Date, Time, UtcDateTime};

use super::access::{Cleared, Piece, READ_LIMIT, Source};
use super::label::Used;
use super::seen::{AROUND, Seen, one_line, plain_brackets};
use crate::commands::event::start_text;
use crate::commands::tools::Tool;
use crate::schedule::Zone;
use crate::tasks::{DayRules, Source as TaskSource, Task, order_later, order_today, unix_ms};

/// The read's name for the model.
pub const READ_TODOS: &str = "read_todos";

/// The source of every to-do. The chat also holds `#todos:<account>` for each account that some of those
/// read came from, so that they go when it is disconnected. No connector's id begins with `#`.
pub const TODOS: &str = "#todos";

/// The read the model is offered.
pub fn read_todos() -> Option<Tool> {
    Tool::read_tool(
        READ_TODOS,
        "The user's open to-dos, with their titles, dates and where they come from. today: the ones \
of today, which are the overdue ones, those due or planned for today and those with no date. open: all \
of them, those put off or for later too.",
        json!({
            "type": "object",
            "properties": {"which": {"type": "string", "enum": ["today", "open"]}},
            "required": ["which"],
            "additionalProperties": false,
        }),
    )
}

/// The to-dos as a [`Source`] for one request.
pub struct Todos<'a> {
    /// From [`read_todos`].
    pub tool: Tool,
    /// Every open one with its blockers, as the store gives them.
    pub open: Vec<Task>,
    /// The names of the mirrors that hold mail, such as `gmail`.
    pub mail: Vec<String>,
    pub rules: DayRules,
    /// The user's day, and when it began (Unix ms).
    pub today: Date,
    pub day_began_ms: i64,
    pub now: UtcDateTime,
    pub zone: &'a (dyn Zone + Sync),
    /// Hears the step (R-21).
    pub step: &'a (dyn Fn(&str) + Sync),
    pub seen: &'a Seen,
}

impl std::fmt::Debug for Todos<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Todos")
            .field("open", &self.open.len())
            .finish_non_exhaustive()
    }
}

/// Where the chat notes that a to-do came from.
fn place_of(task: &Task) -> String {
    match &task.source {
        TaskSource::Mirror {
            account: Some(account),
            ..
        } => format!("{TODOS}:{account}"),
        _ => TODOS.to_owned(),
    }
}

impl Todos<'_> {
    /// The ones asked for, in the order Home shows them, each with whether it waits on another.
    fn asked(&self, arguments: &Value) -> Result<Vec<(&Task, bool)>, &'static str> {
        let now_ms = unix_ms(self.now);
        let later = match arguments["which"].as_str() {
            Some("today") => Vec::new(),
            Some("open") => order_later(&self.open, self.today, now_ms, self.zone),
            _ => return Err("which is today or open"),
        };
        let today = order_today(
            &self.open,
            self.today,
            self.day_began_ms,
            now_ms,
            &self.rules,
        );
        let ready = today.lines.into_iter().map(|line| (line.task, false));
        let waiting = today.waiting.into_iter().map(|line| (line.task, true));
        let later = later.into_iter().map(|line| (line.task, line.on.is_some()));
        Ok(ready.chain(waiting).chain(later).collect())
    }

    /// What the model gets of one beside its title.
    fn state(&self, task: &Task, waits: bool) -> String {
        let day = |date: Date| format!("{} {date}", &date.weekday().to_string()[..3]);
        let hour = |at: Time| format!(" {:02}:{:02}", at.hour(), at.minute());
        let mut said = Vec::new();
        if let Some(due) = task.due {
            // From the day after, whatever its hour, as Home says it.
            if due.date < self.today {
                said.push("overdue".to_owned());
            }
            let at = due.time.map(hour).unwrap_or_default();
            said.push(format!("due {}{at}", day(due.date)));
        }
        if let Some(planned) = task.day {
            said.push(format!("planned for {}", day(planned)));
        }
        if let Some(back) = task.remind.filter(|r| r.is_ahead(unix_ms(self.now))) {
            let back = back.local_in(self.zone);
            let at = match self.rules.day_of(back) == self.today {
                true => hour(back.time()),
                false => String::new(),
            };
            said.push(format!("put off until {}{at}", day(back.date())));
        }
        if said.is_empty() {
            said.push("no date".to_owned());
        }
        if waits {
            said.push("waiting on another to-do".to_owned());
        }
        if let TaskSource::Mirror { name, account, .. } = &task.source {
            // `github` of `github:studio`: his name for the account is for no model.
            let service = account.as_deref().and_then(|a| a.split_once(':'));
            said.push(match service {
                _ if self.mail.contains(name) => "from a mail".to_owned(),
                Some((service, _)) => format!("from {service}"),
                None => format!("from {name}"),
            });
        }
        said.join(", ")
    }

    /// When it is for, as he reads it; empty with no date.
    fn shown_when(&self, task: &Task) -> String {
        let text = |date: Date, time: Option<Time>| {
            let at = date.with_time(time.unwrap_or(Time::MIDNIGHT));
            start_text(at, time.is_none(), self.today.year())
        };
        match (task.due, task.day) {
            (Some(due), _) => format!("Due {}", text(due.date, due.time)),
            (None, Some(day)) => text(day, None),
            (None, None) => String::new(),
        }
    }

    fn look(&self, places: &[Cleared]) -> Result<Vec<Piece>, &'static str> {
        let place = places.first().ok_or("no to-do could be read")?;
        let asked = self.asked(place.arguments())?;
        (self.step)("Looking at your to-dos");
        let mut pieces = vec![Piece::Ours(match asked.is_empty() {
            true => "There are no such to-dos.\n",
            false => "To-dos:\n",
        })];
        let mut found = self.seen.found();
        let mut length = 0;
        for (task, waits) in asked {
            let when = self.shown_when(task);
            let item = Used {
                source: TODOS.to_owned(),
                id: task.id.to_string(),
                title: one_line(&task.title),
                starts: when.clone(),
                when,
                page: None,
            };
            let (mark, title) = (found.number(&item), plain_brackets(&item.title));
            let line = format!("[t{mark}] {}: {title}\n", self.state(task, waits));
            length += line.chars().count();
            if length > READ_LIMIT - AROUND {
                found.more_todos = true;
                pieces.push(Piece::Ours("There are more to-dos than these.\n"));
                break;
            }
            pieces.push(Piece::Read {
                source: TODOS.to_owned(),
                text: line,
                ids: Vec::new(),
            });
            if let Some(date) = task.due.map(|due| due.date).or(task.day) {
                let time = task.due.and_then(|due| due.time);
                let begins = date.with_time(time.unwrap_or(Time::MIDNIGHT));
                found.begins.push((mark, (begins, time.is_none())));
            }
            found.give(item);
        }
        Ok(pieces)
    }
}

impl Source for Todos<'_> {
    fn tool(&self) -> &Tool {
        &self.tool
    }

    /// [`TODOS`], and the accounts that those asked for came from.
    fn goes_to(&self, arguments: &Value) -> Result<Vec<String>, &'static str> {
        let mut places = vec![TODOS.to_owned()];
        for (task, _) in self.asked(arguments)? {
            let place = place_of(task);
            if !places.contains(&place) {
                places.push(place);
            }
        }
        Ok(places)
    }

    fn holds_mail(&self, account: &str, arguments: &Value) -> bool {
        let mail = |task: &Task| match &task.source {
            TaskSource::Mirror { name, .. } => {
                self.mail.contains(name) && place_of(task) == account
            }
            TaskSource::HyperMe => false,
        };
        self.asked(arguments)
            .is_ok_and(|asked| asked.iter().any(|(task, _)| mail(task)))
    }

    fn read(&self, places: Vec<Cleared>) -> BoxFuture<'_, Result<Vec<Piece>, &'static str>> {
        Box::pin(std::future::ready(self.look(&places)))
    }
}
