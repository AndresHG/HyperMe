//! The one change the agent may prepare (specs/922-hyper-agent, R-31 to R-34): a new to-do, an event or a
//! reply to a mail.
//! The model only asks for it; code here makes the plan its card shows, and nothing here
//! writes or sends. [`super::access::Access`] refuses these tools, as all that is not a read.
//!
//! What was read may give a day and a time, and never a word: a title holds only what the user wrote in
//! the chat (R-32a).

use std::collections::HashSet;

use serde_json::{Value, json};
use time::{Date, Duration, PrimitiveDateTime, Time, UtcDateTime};

use super::label::Used;
use super::request::joined;
use super::seen::{Begins, Kind, ListedMail, Seen, shown_title};
use super::todos::TODOS;
use crate::commands::day::folded_words;
use crate::commands::event::{
    self, Asked, DEFAULT_MINUTES, EventError, EventPlan, EventTime, Found, MAX_MINUTES,
    SPANISH_MONTHS, clock_text, parse_iso, start_text,
};
use crate::commands::remind;
use crate::commands::task_actions::{AddTask, Change, Plan, task_title};
use crate::commands::tools::{Tool, ToolClass, ToolSource, object, text};
use crate::config::Connectors;
use crate::lang::{self, Lang};
use crate::mail::draft::shown_name;
use crate::outgoing;
use crate::people::Mailbox;
use crate::registry::Registry;
use crate::schedule::Zone;
use crate::sync::EventStore;
use crate::tasks::{DayRules, Due, Reminder};

pub const ADD_TODO: &str = "add_todo";
pub const ADD_EVENT: &str = "add_event";
pub const DRAFT_MAIL: &str = "draft_mail";

const TITLE: &str = "A short name for it, only in words the user wrote in this chat. Never a word \
                     you read somewhere else.";
const FROM: &str = "The mark of what you took the day from, such as e2. Leave it out when you took it \
                    from nothing you read.";
/// A day, or a day and a time, with no offset: it is the user's own clock.
const WHEN: &str = r"^\d{4}-\d{2}-\d{2}(T\d{2}:\d{2}(:\d{2})?)?$";
const CLOCK: &str = r"^([01]\d|2[0-3]):[0-5]\d$";

/// The changes to offer beside the reads; `None` when a schema does not compile.
pub fn tools() -> Option<[Tool; 3]> {
    let checked = |name: &str, description: &str, key: &str, value: &str| {
        let (name, mut field) = text(name, description);
        field[key] = json!(value);
        (name, field)
    };
    let add_todo = object(
        vec![
            text("title", TITLE),
            checked("day", "Its day, YYYY-MM-DD.", "format", "date"),
            checked("time", "Its time on that day, HH:MM.", "pattern", CLOCK),
            checked(
                "remind",
                "When to remind the user of it, if they asked: YYYY-MM-DDTHH:MM, or the day alone. Always \
                 give the hour when they said one; with no am or pm, the likely one of the day.",
                "pattern",
                WHEN,
            ),
            text("from", FROM),
        ],
        &["title"],
    );
    let all_day = json!({"type": "boolean", "description": "It lasts the whole day of start."});
    let add_event = object(
        vec![
            text("title", TITLE),
            checked(
                "start",
                "When it starts, YYYY-MM-DDTHH:MM in the user's time; the day alone with all_day.",
                "pattern",
                WHEN,
            ),
            checked(
                "end",
                "When it ends, as start. Leave it out with all_day.",
                "pattern",
                WHEN,
            ),
            ("all_day".to_owned(), all_day),
            text(
                "calendar",
                "The calendar the user named in this chat. Give it again when they named it in an \
                 earlier message.",
            ),
            text("from", FROM),
        ],
        &["title", "start"],
    );
    let draft_mail = object(
        vec![text(
            "mail",
            "The mark of the mail it answers, such as m2. Leave it out for a new mail that answers none.",
        )],
        &[],
    );
    let tool = |name: &str, description: &str, schema, class| {
        let (name, description) = (name.to_owned(), description.to_owned());
        Tool::new(name, description, schema, class, ToolSource::BuiltIn)
    };
    Some([
        tool(
            ADD_TODO,
            "Propose one new to-do. The user confirms it on a card.",
            add_todo,
            ToolClass::Local,
        )?,
        tool(
            ADD_EVENT,
            "Propose one new event with no guests. The user confirms it on a card.",
            add_event,
            ToolClass::Outside,
        )?,
        tool(
            DRAFT_MAIL,
            "Propose a draft that replies to one mail. The user edits and confirms it on a card.",
            draft_mail,
            ToolClass::Outside,
        )?,
    ])
}

/// Whether a change may be proposed as the model wrote it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    Fits,
    /// Its day or its times make no sense.
    Unreadable,
    /// Its title is not all in the user's words: told to the model once.
    Title,
}

/// What the user wrote in the chat. Its `Debug` holds none of it.
pub struct His {
    /// The message being answered last.
    messages: Vec<String>,
    words: outgoing::Request,
}

impl std::fmt::Debug for His {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("His")
            .field("messages", &self.messages.len())
            .finish_non_exhaustive()
    }
}

impl His {
    /// `his`: the message being answered; `questions`: every one of the chat, oldest first, that one
    /// too or not.
    pub fn new(his: &str, mut questions: Vec<String>) -> Self {
        if let Some(at) = questions.iter().rposition(|question| question == his) {
            questions.remove(at);
        }
        questions.push(his.to_owned());
        let mut words = outgoing::Request::new(his);
        words.set_left(outgoing::Left::of_chat(None, None, questions.clone()));
        His {
            messages: questions,
            words,
        }
    }

    fn answering(&self) -> &str {
        self.messages.last().map_or("", String::as_str)
    }

    /// The language of his last message that shows one.
    fn spanish(&self) -> bool {
        let last = self.messages.iter().rev().find_map(|m| lang::detect(m));
        last == Some(Lang::Es)
    }
}

/// Whether the change `tool` with `arguments` may be proposed.
pub(super) fn fit(tool: &str, arguments: &Value, his: &His) -> Fit {
    let readable = match tool {
        ADD_TODO => todo_time(arguments).is_some() && remind_at(arguments).is_some(),
        ADD_EVENT => event_time(arguments).is_some(),
        _ => return Fit::Fits,
    };
    if !readable {
        Fit::Unreadable
    } else if title(arguments, his).is_none() {
        Fit::Title
    } else {
        Fit::Fits
    }
}

/// Why a change gets no card to confirm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoCard {
    /// Hyper asks this instead, in the language of the request.
    Ask(String),
    /// Its day or its times make no sense.
    Unreadable,
    /// The event would be over already.
    Over,
    Event(EventError),
    /// It would answer no mail, and only replies can be prepared.
    NewMail,
}

/// What a plan is made with, beside the change itself.
#[derive(Clone, Copy)]
pub struct Around<'a> {
    pub his: &'a His,
    pub seen: &'a Seen,
    pub now: UtcDateTime,
    pub zone: &'a dyn Zone,
    pub rules: &'a DayRules,
}

impl std::fmt::Debug for Around<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Around")
            .field("his", &self.his)
            .finish_non_exhaustive()
    }
}

/// What an event is planned with, beside [`Around`]: what [`event::plan`] takes.
#[derive(Clone, Copy)]
pub struct Events<'a> {
    pub registry: &'a Registry,
    pub connectors: &'a Connectors,
    pub time_zone: &'a str,
    pub cache: &'a dyn EventStore,
}

impl std::fmt::Debug for Events<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Events").finish_non_exhaustive()
    }
}

/// A to-do ready for its card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Todo {
    pub plan: Plan,
    /// What the card says under its title.
    pub lines: Vec<(String, String)>,
    /// When it comes back, or else its day, and whether that is a day with no time.
    pub start: Option<(PrimitiveDateTime, bool)>,
}

impl Todo {
    pub fn title(&self) -> &str {
        match &self.plan.change {
            Change::Add(tasks) => tasks.first().map_or("", |task| &task.title),
            _ => "",
        }
    }

    /// When it reminds, if it does, and its own day, as its card shows them.
    fn reminds(&self, zone: &dyn Zone) -> Option<(PrimitiveDateTime, Option<Begins>)> {
        let Change::Add(tasks) = &self.plan.change else {
            return None;
        };
        let task = tasks.first()?;
        let at = task.remind?.local_in(zone);
        let own = task.due.map(|due| start_of((due.date, due.time)));
        Some((at, own))
    }
}

/// A reply to be written once its card is asked for: the mail it answers and what the user wrote in the chat,
/// all that the email model gets (AC-29). Its `Debug` holds none of it.
#[derive(Clone, PartialEq, Eq)]
pub struct Reply {
    /// The account that received the mail, `google:personal`.
    pub account: String,
    pub thread: String,
    /// Every message of the chat, the one being answered last.
    pub messages: Vec<String>,
    /// Who wrote its last message, by the search that found it, for its card alone: this field is
    /// never sent. With no name when the mail gives none, or one too long to be here whole.
    pub sender: Mailbox,
}

impl std::fmt::Debug for Reply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reply")
            .field("account", &self.account)
            .finish_non_exhaustive()
    }
}

/// The plan of a change.
#[derive(Debug, Clone, PartialEq)]
pub enum Made {
    Todo(Box<Todo>),
    Event(Box<EventPlan>),
    Reply(Box<Reply>),
}

/// A change ready for its card.
#[derive(Debug, Clone, PartialEq)]
pub struct Proposal {
    pub made: Made,
    /// Its title and when it is, for what Chat says of it; of a reply, nothing that the mail holds.
    pub summary: String,
    /// Of a reminder, what its day comes from and when that is, never its title: the reminder's own time
    /// alone reads as the time of the thing.
    pub day_from: Option<String>,
    /// Whether what Chat says of it is in Spanish, the other language being English.
    pub spanish: bool,
}

/// The plan of the change `tool` with `arguments`; an event has none without `events`. Nothing is
/// written or sent.
pub(super) fn proposal(
    tool: &str,
    arguments: &Value,
    around: &Around<'_>,
    events: Option<&Events<'_>>,
) -> Result<Proposal, NoCard> {
    let (made, title, start) = match (tool, events) {
        (ADD_TODO, _) => {
            let todo = todo(arguments, around)?;
            let title = todo.title().to_owned();
            let start = todo.start;
            (Made::Todo(Box::new(todo)), title, start)
        }
        (ADD_EVENT, Some(with)) => {
            let plan = event(arguments, around, with)?;
            let title = plan.preview.arguments()["summary"].as_str();
            let title = title.unwrap_or_default().to_owned();
            let start = plan.when().map(EventTime::start);
            (Made::Event(Box::new(plan)), title, start)
        }
        (DRAFT_MAIL, _) => {
            let reply = Made::Reply(Box::new(reply(arguments, around)?));
            let kind = match around.his.spanish() {
                true => "una respuesta",
                false => "a reply",
            };
            (reply, kind.to_owned(), None)
        }
        _ => return Err(NoCard::Unreadable),
    };
    let spanish = around.his.spanish();
    let text = |(start, all_day)| when_in(spanish, start, all_day, around.local().year());
    let reminds = match &made {
        Made::Todo(todo) => todo.reminds(around.zone),
        _ => None,
    };
    let (summary, day_from) = match (reminds, start) {
        (Some((at, own)), _) => {
            let own = own.map(|own| format!(", {}", text(own)));
            let (own, at) = (own.unwrap_or_default(), text((at, false)));
            let summary = match spanish {
                true => format!("{title}{own}, con un recordatorio el {at}"),
                false => format!("{title}{own}, with a reminder on {at}"),
            };
            (summary, around.day_from(arguments, &text))
        }
        (None, Some(start)) => (format!("{title}, {}", text(start)), None),
        (None, None) => (title, None),
    };
    Ok(Proposal {
        made,
        summary,
        day_from,
        spanish,
    })
}

/// The plan of an [`ADD_TODO`] call. Nothing is written.
pub fn todo(arguments: &Value, around: &Around<'_>) -> Result<Todo, NoCard> {
    let when = todo_time(arguments).ok_or(NoCard::Unreadable)?;
    let remind = remind_at(arguments).ok_or(NoCard::Unreadable)?;
    // As the to-dos write a title, so that the card shows what is saved.
    let title = title(arguments, around.his).map(|title| task_title(&title));
    let start = when.map(start_of);
    let title = title.ok_or_else(|| around.ask(arguments, remind.map(start_of).or(start)))?;
    let remind = remind
        .map(|(day, time)| Reminder::on(day, time.unwrap_or(around.rules.no_hour), around.zone));
    if remind.is_some_and(|at| at.instant() <= around.now) {
        return Err(NoCard::Over);
    }
    let mut lines = Vec::new();
    if let Some((start, all_day)) = start {
        let text = start_text(start, all_day, around.local().year());
        lines.push(("When".to_owned(), text));
    }
    if let Some(at) = &remind {
        let text = remind::shown(at, around.now, around.zone);
        lines.push(("Reminder".to_owned(), text));
        // Always: which hour they said, and for what, is not guessed from their words.
        let from = around.came_from(arguments).map(|(item, _)| named(&item));
        lines.extend(from.map(|item| ("Hyper took the day from".to_owned(), item)));
        lines.push(("Hyper worked out when. Check it.".to_owned(), String::new()));
    } else {
        lines.extend(around.source(arguments, start));
        // Wider than the ready command's own phrases: "¿puedes recordarme…?", "me lo recuerdas".
        let asks = |word: &String| {
            ["remind", "recuerd", "recorda"]
                .iter()
                .any(|w| word.starts_with(w))
        };
        let asked = |m: &String| remind::asked(m) || folded_words(m).iter().any(asks);
        if around.his.messages.iter().any(asked) {
            lines.push(("No reminder set".to_owned(), String::new()));
        }
    }
    let start = remind.map_or(start, |at| Some((at.local_in(around.zone), false)));
    let (day, due) = match when {
        // A reminder moves the day of a to-do, never its due date.
        Some((date, None)) if remind.is_some() => (None, Some(Due { date, time: None })),
        Some((date, Some(time))) => (
            None,
            Some(Due {
                date,
                time: Some(time),
            }),
        ),
        Some((date, None)) => (Some(date), None),
        None => (None, None),
    };
    let task = AddTask {
        title,
        notes: None,
        day,
        due,
        after: None,
        remind,
    };
    let plan = Plan {
        worked_out: false,
        change: Change::Add(vec![task]),
        questions: Vec::new(),
    };
    Ok(Todo { plan, lines, start })
}

/// The plan of an [`ADD_EVENT`] call, for the calendar it gives when the user named it in the
/// chat, or their default. Nothing is sent.
pub fn event(
    arguments: &Value,
    around: &Around<'_>,
    with: &Events<'_>,
) -> Result<EventPlan, NoCard> {
    let when = event_time(arguments).ok_or(NoCard::Unreadable)?;
    let start = Some(when.start());
    let title = title(arguments, around.his).ok_or_else(|| around.ask(arguments, start))?;
    let mut lines = around.source(arguments, start);
    if let EventTime::Timed { start, end } = when {
        let length = end - start;
        if length > Duration::minutes(MAX_MINUTES) {
            let said = match around.his.spanish() {
                true => "Eso dura más de un día. Dime otra hora de fin.",
                false => "That lasts more than a day. Give me another end.",
            };
            return Err(NoCard::Ask(said.to_owned()));
        }
        let usual = length == Duration::minutes(DEFAULT_MINUTES);
        if !usual && !event::end_said(&around.his.messages, start, end) {
            lines.push(("End chosen by Hyper".to_owned(), String::new()));
        }
    }
    let nobody = "none, nobody is invited";
    lines.push(("Guests".to_owned(), nobody.to_owned()));
    let found = Found {
        when,
        messages: &around.his.messages,
        lines: &lines,
    };
    let plan = event::plan(
        &json!({"title": title, "calendar": arguments["calendar"]}),
        Asked::Found(found),
        with.registry,
        with.connectors,
        around.now,
        (around.zone, with.time_zone),
        with.cache,
        around.rules,
    )
    .map_err(NoCard::Event)?;
    match plan.is_over(around.now, around.zone) {
        true => Err(NoCard::Over),
        false => Ok(plan),
    }
}

/// The mark of the mail a [`DRAFT_MAIL`] call answers; none for a new mail.
pub(super) fn answers(arguments: &Value) -> Option<&str> {
    let mark = arguments["mail"].as_str()?;
    Some(mark).filter(|mark| !mark.trim().is_empty())
}

/// The reply of a [`DRAFT_MAIL`] call. Two people among the mails found whom the user's words fit as well get
/// none: Hyper asks which (R-33).
pub fn reply(arguments: &Value, around: &Around<'_>) -> Result<Reply, NoCard> {
    let (his, spanish) = (&around.his.messages, around.his.spanish());
    let mark = answers(arguments).ok_or(NoCard::NewMail)?;
    let marked = around.seen.marked(mark).map(|(item, _)| item);
    let mails = around.seen.mails();
    let Some((item, mail)) = mails.iter().find(|(item, _)| Some(item) == marked.as_ref()) else {
        let which = match spanish {
            true => "¿A qué correo respondo?",
            false => "Which mail shall I reply to?",
        };
        return Err(NoCard::Ask(which.to_owned()));
    };
    let mut said = said_of(his, &mail.from, &mail.address);
    said.retain(|word| !is_small(word));
    let mut people = vec![mail];
    for (_, other) in &mails {
        let as_well = said_of(his, &other.from, &other.address);
        let fits = !said.is_empty() && said.iter().all(|word| as_well.contains(word));
        let same = |known: &&ListedMail| known.address.eq_ignore_ascii_case(&other.address);
        if fits && !people.iter().any(same) {
            people.push(other);
        }
    }
    if people.len() > 1 {
        let who = |mail: &&ListedMail| match shown_name(&mail.from) {
            None => mail.address.clone(),
            Some(name) => format!("{name} ({})", mail.address),
        };
        let who: Vec<String> = people.iter().map(who).collect();
        return Err(NoCard::Ask(match spanish {
            true => format!("¿A quién respondo: {}?", joined(&who, "o")),
            false => format!("Who shall I reply to: {}?", joined(&who, "or")),
        }));
    }
    Ok(Reply {
        account: item.source.clone(),
        thread: item.id.clone(),
        messages: his.clone(),
        sender: Mailbox {
            address: Some(mail.address.clone()).filter(|address| !address.is_empty()),
            name: shown_name(&mail.from).filter(|name| !name.ends_with('…')),
        },
    })
}

/// What of a person the user wrote in `his` messages: the words of the name, and the address when it is whole.
fn said_of(his: &[String], name: &str, address: &str) -> Vec<String> {
    let words: Vec<String> = his.iter().flat_map(|m| folded_words(m)).collect();
    let mut said = folded_words(name);
    said.retain(|word| words.contains(word));
    let edges = |c: char| !c.is_alphanumeric();
    let mut whole = his.iter().flat_map(|m| m.split_whitespace());
    if !address.is_empty() && whole.any(|w| w.trim_matches(edges).eq_ignore_ascii_case(address)) {
        said.push(address.to_lowercase());
    }
    said
}

/// A word too common to tell who somebody is, in the user's two languages.
fn is_small(word: &str) -> bool {
    word.chars().count() < 3 || ["del", "los", "las", "the", "and"].contains(&word)
}

/// Whether the user wrote the address of a person, or the whole of a name of two words or more: otherwise it
/// is Hyper's guess (R-33).
pub fn is_named(his: &[String], name: &str, address: &str) -> bool {
    let (said, name) = (said_of(his, name, address), folded_words(name));
    let telling: HashSet<_> = name.iter().filter(|word| !is_small(word)).collect();
    let whole = telling.len() > 1 && name.iter().all(|word| said.contains(word));
    whole || said.contains(&address.to_lowercase())
}

impl Around<'_> {
    fn local(&self) -> PrimitiveDateTime {
        let local = self.now.to_offset(self.zone.offset_at(self.now));
        PrimitiveDateTime::new(local.date(), local.time())
    }

    /// Where the day of a change comes from, which is Hyper when it has no mark and the message being
    /// answered does not hold all of it; beside a mark, whether Hyper chose the hour, which neither that
    /// item's line nor the message holds; and the day and the time that message says, when the change has
    /// others or none. `start` is the change's own, and whether it is a day with no time.
    fn source(
        &self,
        arguments: &Value,
        start: Option<(PrimitiveDateTime, bool)>,
    ) -> Vec<(String, String)> {
        let local = self.local();
        let said = event::day_said(self.his.answering(), local, self.rules);
        let mut lines = Vec::new();
        if let Some((start, all_day)) = start {
            let from = self.came_from(arguments).map(|(item, _)| item);
            let hour = clock_text(start.time());
            let found = |item: &Used| all_day || item.starts.ends_with(&hour);
            let known = from.as_ref().is_some_and(found)
                || said.iter().flatten().any(|said| {
                    (from.is_some() || said.date == start.date())
                        && (all_day || said.time == Some(start.time()))
                });
            lines.extend(from.map(|item| ("Hyper took the day from".to_owned(), named(&item))));
            if !known {
                lines.push(("Time chosen by Hyper".to_owned(), String::new()));
            }
        }
        let [plainly, ..] = said;
        if let Some(said) = plainly.and_then(|said| Some(said.date.with_time(said.time?)))
            && start != Some((said, false))
        {
            let text = start_text(said, false, local.year());
            lines.push(("You said".to_owned(), text));
        }
        lines
    }

    /// The item whose mark the model gave, and who wrote it when it is a mail Hyper opened.
    fn came_from(&self, arguments: &Value) -> Option<(Used, Option<String>)> {
        self.seen.marked(arguments["from"].as_str()?)
    }

    /// What the day of a reminder comes from, for Chat: what kind of thing and when that is, never a word of
    /// it.
    fn day_from(&self, arguments: &Value, text: &dyn Fn(Begins) -> String) -> Option<String> {
        let (item, _) = self.came_from(arguments)?;
        let (kind, begins) = match (self.seen.kind(&item)?, self.his.spanish()) {
            (Kind::Mail, true) => ("un correo", None),
            (Kind::Mail, false) => ("a mail", None),
            (Kind::Event(begins), true) => ("un evento", begins),
            (Kind::Event(begins), false) => ("an event", begins),
            (Kind::Todo(begins), true) => ("una tarea tuya", begins),
            (Kind::Todo(begins), false) => ("a to-do of yours", begins),
        };
        let when = begins.map(text);
        Some(match (self.his.spanish(), when) {
            (true, Some(when)) => format!("El día sale de {kind}: {when}."),
            (true, None) => format!("El día sale de {kind}."),
            (false, Some(when)) => format!("The day comes from {kind}: {when}."),
            (false, None) => format!("The day comes from {kind}."),
        })
    }

    /// The question for a change whose title is not in the user's words. It says no word of the title,
    /// nor what the mail asks for.
    fn ask(&self, arguments: &Value, start: Option<(PrimitiveDateTime, bool)>) -> NoCard {
        let spanish = self.his.spanish();
        let year = self.local().year();
        let when = start.map(|(start, all_day)| when_in(spanish, start, all_day, year));
        let wrote = self.came_from(arguments).and_then(|(_, wrote)| wrote);
        let mut said = Vec::new();
        if let Some(name) = wrote {
            said.push(match spanish {
                true => format!("He leído un correo de {name}."),
                false => format!("I read a mail from {name}."),
            });
        }
        said.push(match (spanish, when) {
            (true, Some(when)) => format!("¿Cómo lo llamo? Tengo esto: {when}."),
            (true, None) => "¿Cómo lo llamo?".to_owned(),
            (false, Some(when)) => format!("What shall I call it? I have this: {when}."),
            (false, None) => "What shall I call it?".to_owned(),
        });
        NoCard::Ask(said.join(" "))
    }
}

/// An item that was read, on one line: `"Car check-up", Tue 12 Jan, 10:00 (personal)`, or
/// `(your to-dos)`.
fn named(item: &Used) -> String {
    let mut text = format!("\"{}\"", shown_title(&item.title));
    if !item.starts.is_empty() {
        text.push_str(&format!(", {}", item.starts));
    }
    if item.source == TODOS {
        text.push_str(" (your to-dos)");
    } else if let Some((_, account)) = item.source.split_once(':') {
        text.push_str(&format!(" ({account})"));
    }
    text
}

/// The title in the user's own words and spelling, with a capital first when the model gave it one.
fn title(arguments: &Value, his: &His) -> Option<String> {
    let asked = arguments["title"].as_str()?;
    let title = his.words.title(asked)?;
    let first = asked.chars().find(|c| c.is_alphanumeric());
    Some(match first.is_some_and(char::is_uppercase) {
        true => task_title(&title),
        false => title,
    })
}

/// The day and the time of a to-do: `None` when they cannot be read, a time with no day too.
fn todo_time(arguments: &Value) -> Option<Option<(Date, Option<Time>)>> {
    let (day, time) = (arguments["day"].as_str(), arguments["time"].as_str());
    let Some(day) = day else {
        return time.is_none().then_some(None);
    };
    let whole = time.map_or_else(|| day.to_owned(), |time| format!("{day}T{time}"));
    let read = parse_iso(&whole)?;
    (read.1.is_some() == time.is_some()).then_some(Some(read))
}

/// When to remind of a to-do, if asked: `None` when it cannot be read.
fn remind_at(arguments: &Value) -> Option<Option<(Date, Option<Time>)>> {
    let Some(at) = arguments["remind"].as_str() else {
        return Some(None);
    };
    parse_iso(at).map(Some)
}

/// When a to-do starts, and whether that is a day with no time.
fn start_of((date, time): (Date, Option<Time>)) -> (PrimitiveDateTime, bool) {
    (
        date.with_time(time.unwrap_or(Time::MIDNIGHT)),
        time.is_none(),
    )
}

/// When an event is; `None` when it cannot be read, ends before it starts or lasts several whole days.
fn event_time(arguments: &Value) -> Option<EventTime> {
    let (date, time) = parse_iso(arguments["start"].as_str()?)?;
    let end = match arguments["end"].as_str() {
        Some(end) => Some(parse_iso(end)?),
        None => None,
    };
    if arguments["all_day"] == true {
        let one_day = end.is_none_or(|(end, _)| end == date);
        return one_day.then_some(EventTime::AllDay(date));
    }
    let start = date.with_time(time?);
    let end = match end {
        Some((date, time)) => date.with_time(time?),
        None => start.checked_add(Duration::minutes(DEFAULT_MINUTES))?,
    };
    (end > start).then_some(EventTime::Timed { start, end })
}

/// When a change is, as Hyper says it in Chat.
fn when_in(spanish: bool, start: PrimitiveDateTime, all_day: bool, this_year: i32) -> String {
    match spanish {
        true => spanish_start(start, all_day, this_year),
        false => start_text(start, all_day, this_year),
    }
}

/// [`start_text`] in Spanish, for a question: "jue 7 ene, 17:30".
fn spanish_start(start: PrimitiveDateTime, all_day: bool, this_year: i32) -> String {
    const DAYS: [&str; 7] = ["lun", "mar", "mié", "jue", "vie", "sáb", "dom"];
    let day = DAYS[usize::from(start.weekday().number_days_from_monday())];
    let month = SPANISH_MONTHS[usize::from(u8::from(start.month())) - 1];
    let mut text = format!("{day} {} {month}", start.day());
    if start.year() != this_year {
        text.push_str(&format!(" {}", start.year()));
    }
    if !all_day {
        text.push_str(&format!(", {:02}:{:02}", start.hour(), start.minute()));
    }
    text
}

#[cfg(test)]
mod tests {
    use time::UtcOffset;
    use time::macros::datetime;

    use super::*;

    struct Madrid;

    impl Zone for Madrid {
        fn offset_at(&self, _: UtcDateTime) -> UtcOffset {
            UtcOffset::from_hms(1, 0, 0).unwrap()
        }
    }

    /// The to-do of `asked`, for a message of the user's, once `item` was read.
    fn todo_after(
        his: &str,
        item: Used,
        mail: Option<ListedMail>,
        asked: &Value,
    ) -> Result<Todo, NoCard> {
        let seen = Seen::default();
        seen.found().give(item);
        seen.found().mail.listed.extend(mail);
        let around = Around {
            his: &His::new(his, Vec::new()),
            seen: &seen,
            now: datetime!(2027-01-04 08:00 UTC).to_utc(),
            zone: &Madrid,
            rules: &DayRules::default(),
        };
        todo(asked, &around)
    }

    fn item(source: &str, title: &str, when: &str) -> Used {
        Used {
            source: source.to_owned(),
            id: "1".to_owned(),
            title: title.to_owned(),
            when: when.to_owned(),
            starts: when.to_owned(),
            page: None,
        }
    }

    /// AC-29 (R-32a): the question for a name says whose mail Hyper opened, never a word of it. A mail
    /// that was only listed is not said to be read.
    #[test]
    fn the_question_names_who_wrote_the_mail_and_no_more() {
        for (opened, question) in [
            (
                true,
                "He leído un correo de Nora Vidal. ¿Cómo lo llamo? Tengo esto: jue 7 ene, 17:30.",
            ),
            (false, "¿Cómo lo llamo? Tengo esto: jue 7 ene, 17:30."),
        ] {
            let form = item("google:work", "The signed form", "Mon 4 Jan, 08:00");
            let mail = ListedMail {
                number: 1,
                from: "Nora Vidal".to_owned(),
                address: "nora@example.com".to_owned(),
                opened,
            };
            let asked = json!({"title": "Send the signed form", "day": "2027-01-07",
                               "time": "17:30", "from": "[m1]"});
            let made = todo_after("Apúntame lo que me pide Nora", form, Some(mail), &asked);
            assert_eq!(made, Err(NoCard::Ask(question.to_owned())));
        }
    }

    /// AC-24a (R-32a): one of its two times that cannot be read is enough to tell the model so, before any card.
    #[test]
    fn a_todo_with_one_time_that_cannot_be_read_does_not_fit() {
        let his = His::new("Lunch", Vec::new());
        let (good, bad) = ("2027-01-07", "2027-02-30");
        for (day, remind, fits) in [
            (good, good, Fit::Fits),
            (bad, good, Fit::Unreadable),
            (good, bad, Fit::Unreadable),
        ] {
            let asked = json!({"title": "Lunch", "day": day, "remind": remind});
            assert_eq!(fit(ADD_TODO, &asked, &his), fits, "{asked}");
        }
    }

    /// AC-26 (R-33): a word of three letters tells who somebody is, and one of two does not.
    #[test]
    fn a_short_name_is_a_name() {
        for (name, named) in [("Ana Gil", true), ("Li Wu", false)] {
            let his = [format!("Answer {name}")];
            assert_eq!(is_named(&his, name, "someone@example.com"), named, "{name}");
        }
    }

    /// The mail of these senders, each in a thread of its own, `m1` first.
    fn mails(senders: &[(&str, &str)]) -> Seen {
        let seen = Seen::default();
        for (at, (from, address)) in senders.iter().enumerate() {
            let mut thread = item("google:work", "The form", "Mon 4 Jan, 08:00");
            thread.id = format!("thread-{}", at + 1);
            seen.found().give(thread);
            seen.found().mail.listed.push(ListedMail {
                number: at + 1,
                from: (*from).to_owned(),
                address: (*address).to_owned(),
                opened: false,
            });
        }
        seen
    }

    /// The reply asked for with `asked` after these messages, the last being answered.
    fn reply_after(messages: &[&str], seen: &Seen, asked: &Value) -> Result<Reply, NoCard> {
        let questions = messages.iter().map(|m| (*m).to_owned()).collect();
        let around = Around {
            his: &His::new(messages[messages.len() - 1], questions),
            seen,
            now: datetime!(2027-01-04 08:00 UTC).to_utc(),
            zone: &Madrid,
            rules: &DayRules::default(),
        };
        reply(asked, &around)
    }

    /// AC-29 (slice 7, decision 4): what a reply is written from is the one thread its mark names and what
    /// the user wrote in the chat, and no log shows either. With no mark it answers no mail; a mark of
    /// anything else is asked about.
    #[test]
    fn a_draft_gets_one_thread_and_his_words() {
        let seen = mails(&[
            ("Sam Rivera", "sam@example.com"),
            ("Nora Vidal", "nora@example.com"),
        ]);
        seen.found().give(item(TODOS, "Send the form", ""));
        let his = ["Find Nora's mail", "Say it goes out on Friday"];
        let made = reply_after(&his, &seen, &json!({"mail": "[m2]"})).unwrap();
        assert_eq!(
            (made.account.as_str(), made.thread.as_str()),
            ("google:work", "thread-2")
        );
        assert_eq!(made.messages, his);
        assert!(!format!("{made:?}").contains("Friday"));
        for none in [json!({}), json!({"mail": " "})] {
            assert_eq!(reply_after(&his, &seen, &none), Err(NoCard::NewMail));
        }
        for wrong in ["m9", "t3"] {
            let asked = reply_after(&his, &seen, &json!({"mail": wrong}));
            let which = "Which mail shall I reply to?".to_owned();
            assert_eq!(asked, Err(NoCard::Ask(which)), "{wrong}");
        }
    }

    /// AC-26 (R-33): a reply carries who it answers, for its card: the address, and the name only when the
    /// mail gives one and it is here whole.
    #[test]
    fn a_reply_carries_who_it_answers() {
        let long =
            super::super::seen::cut("Nora Vidal of the harbour office and the eastern pier", 40);
        for (from, name) in [
            ("Nora Vidal", Some("Nora Vidal")),
            ("nora@example.com", None),
            ("", None),
            (long.as_str(), None),
        ] {
            let seen = mails(&[(from, "nora@example.com")]);
            let made = reply_after(&["Reply to it"], &seen, &json!({"mail": "m1"})).unwrap();
            assert_eq!(made.sender.name.as_deref(), name, "{from}");
            assert_eq!(made.sender.address.as_deref(), Some("nora@example.com"));
            assert!(!format!("{made:?}").contains("ora"), "{made:?}");
        }
        let nobody = mails(&[("Nora Vidal", "")]);
        let made = reply_after(&["Reply to it"], &nobody, &json!({"mail": "m1"})).unwrap();
        assert_eq!(made.sender.address, None);
    }

    /// AC-26 (R-33): two people whom the user's words fit as well get no card and a question with their
    /// addresses, until the user says which; two mails of one person, or a name nobody else has, get one.
    #[test]
    fn two_people_who_fit_are_asked_about() {
        let seen = mails(&[
            ("Marco Ruiz", "marco.ruiz@example.com"),
            ("Marco Polo", "marco.polo@example.com"),
            ("Marco Ruiz", "Marco.Ruiz@example.com"),
            ("Nora Vidal", "nora@example.com"),
        ]);
        let which = |messages: &[&str], mark| {
            let made = reply_after(messages, &seen, &json!({"mail": mark}));
            made.map(|reply| reply.thread)
        };
        let asks = |text: &str| Err::<String, _>(NoCard::Ask(text.to_owned()));
        assert_eq!(
            which(&["Reply to Marco"], "m1"),
            asks(
                "Who shall I reply to: Marco Ruiz (marco.ruiz@example.com) or Marco Polo \
                 (marco.polo@example.com)?"
            )
        );
        assert_eq!(
            which(&["Contéstale a Marco que el viernes está bien"], "m2"),
            asks(
                "¿A quién respondo: Marco Polo (marco.polo@example.com) o Marco Ruiz \
                 (marco.ruiz@example.com)?"
            )
        );
        // A name that holds an address is none: the address alone.
        let posing = mails(&[
            ("Marco Ruiz", "marco.ruiz@example.com"),
            ("Marco, marco.polo@example.com", "pier@example.net"),
        ]);
        assert_eq!(
            reply_after(&["Reply to Marco"], &posing, &json!({"mail": "m1"})),
            Err(NoCard::Ask(
                "Who shall I reply to: Marco Ruiz (marco.ruiz@example.com) or pier@example.net?"
                    .to_owned()
            ))
        );
        let said = ["Reply to Marco", "Marco Ruiz"];
        assert_eq!(which(&said, "m1"), Ok("thread-1".to_owned()));
        // The other one, once the user has said which, is asked about again and never prepared.
        assert!(which(&said, "m2").is_err());
        let address = ["Reply to Marco", "marco.polo@example.com."];
        assert_eq!(which(&address, "m2"), Ok("thread-2".to_owned()));
        assert_eq!(which(&["Reply to Nora"], "m4"), Ok("thread-4".to_owned()));
        // The small words of a name say nobody.
        let seen = mails(&[
            ("Banco de Muestra", "banco@example.com"),
            ("Taller de los Pinos", "taller@example.com"),
        ]);
        let his = ["Responde al correo de los recibos"];
        assert!(reply_after(&his, &seen, &json!({"mail": "m1"})).is_ok());
    }

    /// AC-26 (R-33): a person is Hyper's guess until the user has written the whole name or the address. A name
    /// of one word is always one.
    #[test]
    fn a_name_not_said_whole_is_a_guess() {
        for (his, named) in [
            ("Reply to Nora", false),
            ("Reply to nora VIDAL", true),
            ("Reply to nora@example.com, please", true),
            ("Reply to eleanora@example.com", false),
        ] {
            let his = [his.to_owned()];
            assert_eq!(is_named(&his, "Nora Vidal", "nora@example.com"), named);
            for short in ["", "Nora", "Nora to"] {
                assert!(!is_named(&his, short, "other@example.com"));
            }
        }
    }

    /// What Chat says of the to-do `asked`, for a message of the user's, once `item` was read.
    fn said_after(
        his: &str,
        item: Used,
        begins: Option<Begins>,
        mail: Option<ListedMail>,
        asked: &Value,
    ) -> (String, Option<String>) {
        let seen = Seen::default();
        seen.found().give(item);
        seen.found().begins.extend(begins.map(|begins| (1, begins)));
        seen.found().mail.listed.extend(mail);
        let around = Around {
            his: &His::new(his, Vec::new()),
            seen: &seen,
            now: datetime!(2027-01-04 08:00 UTC).to_utc(),
            zone: &Madrid,
            rules: &DayRules::default(),
        };
        let made = proposal(ADD_TODO, asked, &around, None).unwrap();
        (made.summary, made.day_from)
    }

    /// AC-24a (R-31): a reminder an hour before an event is told as a reminder, beside the event's own hour,
    /// and with no word of the event.
    #[test]
    fn a_reminder_is_told_beside_the_hour_of_its_event() {
        for (his, title, summary, from) in [
            (
                "Remind me of the dentist an hour before",
                "dentist",
                "Dentist, with a reminder on Thu 7 Jan, 15:30",
                "The day comes from an event: Thu 7 Jan, 16:30.",
            ),
            (
                "Recuérdame lo del dentista una hora antes",
                "dentista",
                "Dentista, con un recordatorio el jue 7 ene, 15:30",
                "El día sale de un evento: jue 7 ene, 16:30.",
            ),
        ] {
            let event = item("google:personal", "Clínica Sol", "Thu 7 Jan, 16:30");
            let begins = (datetime!(2027-01-07 16:30), false);
            let asked = json!({"title": title, "remind": "2027-01-07T15:30", "from": "e1"});
            let said = said_after(his, event, Some(begins), None, &asked);
            assert_eq!(said, (summary.to_owned(), Some(from.to_owned())));
        }
    }

    /// AC-24a (R-31): a reminder the day before something is due says both days, and that they come from a mail,
    /// whose own hour is not the day's.
    #[test]
    fn a_reminder_is_told_beside_its_due_date() {
        for (his, title, summary, from) in [
            (
                "Remind me of the deposit for the hall the day before it is due",
                "deposit for the hall",
                "Deposit for the hall, Fri 8 Jan, with a reminder on Thu 7 Jan, 09:00",
                "The day comes from a mail.",
            ),
            (
                "Recuérdame la señal de la sala el día antes de que venza",
                "señal de la sala",
                "Señal de la sala, vie 8 ene, con un recordatorio el jue 7 ene, 09:00",
                "El día sale de un correo.",
            ),
        ] {
            let thread = item("google:work", "Your booking", "Mon 4 Jan, 08:00");
            let mail = ListedMail {
                number: 1,
                from: "Nora Vidal".to_owned(),
                address: "nora@example.com".to_owned(),
                opened: true,
            };
            let asked = json!({"title": title, "day": "2027-01-08", "remind": "2027-01-07T09:00",
                               "from": "m1"});
            let said = said_after(his, thread, None, Some(mail), &asked);
            assert_eq!(said, (summary.to_owned(), Some(from.to_owned())));
        }
    }

    /// AC-24a (R-32a): a day taken from one of the user's own to-dos says so.
    #[test]
    fn a_day_from_a_todo_says_so() {
        let visa = item(TODOS, "Renew the visa", "Tue 12 Jan");
        let asked = json!({"title": "visa", "day": "2027-01-11", "from": "t1"});
        let made = todo_after("Remind me of the visa the day before", visa, None, &asked);
        let source = "\"Renew the visa\", Tue 12 Jan (your to-dos)";
        let line = ("Hyper took the day from".to_owned(), source.to_owned());
        assert_eq!(made.unwrap().lines[1], line);
    }
}
