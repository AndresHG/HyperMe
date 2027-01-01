//! "Hyper, put lunch with Sam on my calendar on Thursday at one" (specs/232-calendar, part B,
//! slice B3): the built-in `create_event` tool, and the plan a valid call becomes.
//!
//! The model fills only what the user said (R-24): the title, the start as words and as a value,
//! an end or a length when said, "all day", a place and a calendar's label when said. Rust reads
//! the dates from the words (R-25, `dates.rs`), picks the account (R-26), asks the action gate,
//! which must answer Confirm (R-28), and builds the card's `Preview`. Clashes come from the cache
//! at once, or from one read that never holds the card back (R-27). Nothing here writes: ↵ and
//! the one call are slice B4's, on the ticket path of `voice_commands.rs`.
//!
//! No event's content reaches a log or a trace from here: this module logs nothing.

use std::fmt;
use std::time::Duration as Wait;

use serde_json::{Map, Value, json};
use time::{Date, Duration, Month, PrimitiveDateTime, Time, UtcDateTime};

use super::dates::{self, At, DateCheck, Reading};
use super::tools::{ToolRegistry, object, text, when};
use crate::actions::{Gate, Preview, gate, preview};
use crate::agent::seen::shown_title;
use crate::config::Connectors;
use crate::connector_settings::AccountEntry;
use crate::connector_setup::may_use;
use crate::dictionary;
use crate::registry::{Action, Connector, Registry};
use crate::schedule::Zone;
use crate::sync::{self, Event, EventStore, ToolCaller, local_day, local_midnight};
use crate::tasks::DayRules;

/// The built-in tool's name, the same as the preset's action (`plan_only`, so Google's own
/// tool never reaches the router).
pub const CREATE_EVENT: &str = "create_event";

/// How long an event lasts when no end or length was said (CAL-7).
pub const DEFAULT_MINUTES: i64 = 30;

/// The longest end or length a timed event takes from what was said: a day (review of PR 468).
pub(crate) const MAX_MINUTES: i64 = 24 * 60;

/// How long the clash read may take before the card says "Clashes not checked" (R-27).
pub const CLASH_LIMIT: Wait = Wait::from_secs(2);

/// Why an event command stopped before any write. Each is shown on the card without ↵.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventError {
    /// No Google account with the calendar is connected and on.
    NoAccount,
    /// Two or more accounts may add events and none is the default (R-26).
    NoDefault,
    /// The calendar said matches no account: the name as said (R-26).
    UnknownCalendar(String),
    /// The gate refused, or did not answer Confirm (R-28, R-33).
    Refused(String),
    /// Neither a time nor "all day" was said (R-25): the card shows what it has and asks for
    /// one.
    NoTime(Box<Preview>),
}

impl fmt::Display for EventError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EventError::NoAccount => write!(
                f,
                "Connect Google in Settings → Connectors to add events to your calendar"
            ),
            EventError::NoDefault => {
                write!(f, "Choose a default for events in Settings → Connectors")
            }
            EventError::UnknownCalendar(said) => write!(
                f,
                "No calendar called \"{said}\": add it in Settings → Connectors"
            ),
            EventError::Refused(reason) => write!(f, "{reason}"),
            EventError::NoTime(_) => write!(f, "Say a time for the event, or \"all day\""),
        }
    }
}

impl std::error::Error for EventError {}

/// When the event is, in the user's local time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventTime {
    Timed {
        start: PrimitiveDateTime,
        end: PrimitiveDateTime,
    },
    AllDay(Date),
}

impl EventTime {
    /// Its start, and whether that is a day with no time.
    pub(crate) fn start(self) -> (PrimitiveDateTime, bool) {
        match self {
            EventTime::Timed { start, .. } => (start, false),
            EventTime::AllDay(date) => (date.midnight(), true),
        }
    }
}

/// An event on the same account's calendar that the new one overlaps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clash {
    pub title: String,
    /// Its local start, or `None` for an all-day event.
    pub start: Option<Time>,
}

/// What the card's clash line says (R-27).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Clashes {
    /// The read for a day outside the cache has not answered: "Checking for clashes…".
    Checking,
    /// Every overlapping event, earliest first; none is no line.
    Found(Vec<Clash>),
    /// The read failed or took more than [`CLASH_LIMIT`].
    NotChecked,
}

impl Clashes {
    /// The card's lines.
    pub fn lines(&self) -> Vec<String> {
        match self {
            Clashes::Checking => vec!["Checking for clashes…".to_owned()],
            Clashes::NotChecked => vec!["Clashes not checked".to_owned()],
            Clashes::Found(found) => found
                .iter()
                .map(|clash| (shown_title(&clash.title), clash.start))
                .map(|(title, start)| match start {
                    Some(t) => format!("Overlaps with \"{title}\" {}", clock_text(t)),
                    None => format!("Overlaps with \"{title}\" all day"),
                })
                .collect(),
        }
    }
}

/// An event ready for its card: where it goes, the one call ↵ makes, and what the card shows.
#[derive(Debug, Clone, PartialEq)]
pub struct EventPlan {
    pub connector: String,
    pub server: String,
    pub tool: String,
    /// It holds the account and the arguments of the one call, which never names guests (CAL-6).
    pub preview: Preview,
    pub clashes: Clashes,
}

impl EventPlan {
    /// When it is, read back from what ↵ sends: there is no other copy (spec 922, R-32).
    pub fn when(&self) -> Option<EventTime> {
        when_sent(self.preview.arguments())
    }

    /// Whether it is over by `now`.
    pub fn is_over(&self, now: UtcDateTime, zone: &dyn Zone) -> bool {
        self.when().is_some_and(|when| bounds(&when, zone).1 <= now)
    }
}

/// The time in the arguments of the call: `None` for none, and for what the card cannot say.
fn when_sent(arguments: &Value) -> Option<EventTime> {
    let at = |key: &str| {
        let (date, time) = parse_iso(arguments[key].as_str()?)?;
        Some(PrimitiveDateTime::new(date, time?))
    };
    let (start, end) = (at("startTime")?, at("endTime")?);
    if arguments["allDay"] != true {
        return Some(EventTime::Timed { start, end });
    }
    let day = start.date();
    let whole = start == day.midnight() && Some(end) == day.next_day().map(Date::midnight);
    whole.then_some(EventTime::AllDay(day))
}

/// A time that was found for the user, for a chat they may have named a calendar in (spec 922,
/// R-32a).
#[derive(Debug, Clone, Copy)]
pub struct Found<'a> {
    pub when: EventTime,
    /// What the user wrote in the chat, the message being answered last.
    pub messages: &'a [String],
    /// What the card says after the calendar, such as where the time comes from.
    pub lines: &'a [(String, String)],
}

/// Where the time and the calendar of an event come from.
#[derive(Debug, Clone, Copy)]
pub enum Asked<'a> {
    /// What the user said, the name stripped: they are read from these words.
    Words(&'a str),
    Found(Found<'a>),
}

/// The event `create_event` made, from its answer (B1): the Event itself as structured content,
/// or as JSON text when the server gave only text.
pub fn created(answer: &Value) -> Option<Value> {
    if answer["structuredContent"].is_object() {
        return Some(answer["structuredContent"].clone());
    }
    answer["content"][0]["text"]
        .as_str()
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .filter(Value::is_object)
}

/// The event's Google Calendar page, for the done card's Open (R-29): only an https link with no
/// port to `calendar.google.com`, or to `www.google.com` under `/calendar/`, read with its dot
/// segments resolved, so `…/calendar/../url?q=…` is not a Calendar page (security review of PR
/// 517).
pub fn open_link(event: &Value) -> Option<String> {
    let link = url::Url::parse(event["htmlLink"].as_str()?).ok()?;
    let calendar = match link.host_str()? {
        "calendar.google.com" => true,
        "www.google.com" => link.path().starts_with("/calendar/"),
        _ => false,
    };
    let plain = link.scheme() == "https"
        && link.port().is_none()
        && link.username().is_empty()
        && link.password().is_none();
    (calendar && plain).then(|| link.to_string())
}

/// The connector's event action, if it has one: the preset's `create_event`, plan only.
fn event_action(connector: &Connector) -> Option<&Action> {
    connector
        .actions
        .iter()
        .find(|a| a.tool == CREATE_EVENT && a.plan_only)
}

/// An account whose connector can add events, whether or not this account may yet.
#[derive(Clone, Copy)]
struct Calendar<'a> {
    account: &'a AccountEntry,
    connector: &'a Connector,
    action: &'a Action,
}

impl Calendar<'_> {
    /// The account may add events: the write feature saved and its scope granted (R-33).
    fn allowed(&self) -> bool {
        self.action
            .needs
            .as_ref()
            .is_none_or(|needs| may_use(self.connector, self.account, needs))
    }
}

/// The accounts that are on and whose connector has the event action, in the order added.
fn calendars<'a>(registry: &'a Registry, connectors: &'a Connectors) -> Vec<Calendar<'a>> {
    connectors
        .accounts
        .iter()
        .filter(|a| a.enabled)
        .filter_map(|account| {
            let connector = registry.get(&account.connector)?;
            let action = event_action(connector)?;
            Some(Calendar {
                account,
                connector,
                action,
            })
        })
        .collect()
}

/// Whether an event could be added now: an account is on that may add them, and its tool asks first.
pub fn may_add(registry: &Registry, connectors: &Connectors) -> bool {
    let all = calendars(registry, connectors);
    let mut gates = all
        .iter()
        .map(|c| gate(c.connector, c.account, &c.action.tool));
    gates.any(|gate| gate == Ok(Gate::Confirm))
}

/// An ISO 8601 date, or a date and time with or without its offset (R-11).
const DATE_OR_TIME: &str =
    r"^\d{4}-\d{2}-\d{2}(T\d{2}:\d{2}(:\d{2}(\.\d+)?)?(Z|[+-]\d{2}:\d{2})?)?$";

fn tool_schema(labels: &[&str]) -> Value {
    let mut fields = vec![text(
        "title",
        "A short title for the event, in the user's words.",
    )];
    fields.extend(when("when", "when_iso", json!({"pattern": DATE_OR_TIME})));
    fields.extend(when("end", "end_iso", json!({"pattern": DATE_OR_TIME})));
    fields.push((
        "all_day".to_owned(),
        json!({"type": "boolean", "description": "True only when the user said \"all day\"."}),
    ));
    fields.push(text("location", "The place, only when said."));
    fields.push(text(
        "calendar",
        &format!(
            "The calendar, only when the user named one (\"in my work calendar\"). Connected: {}.",
            labels.join(", ")
        ),
    ));
    let mut schema = object(fields, &["title"]);
    schema["properties"]["title"]["minLength"] = json!(1);
    schema["properties"]["end"]["description"] =
        json!("The end or the length, only when said (\"until three\", \"for an hour\").");
    schema
}

impl ToolRegistry {
    /// Adds `create_event` when an account may add events (R-24, R-33).
    pub fn with_events(self, registry: &Registry, connectors: &Connectors) -> ToolRegistry {
        let all = calendars(registry, connectors);
        if !all.iter().any(Calendar::allowed) {
            return self;
        }
        let labels: Vec<&str> = all.iter().map(|c| c.account.label.as_str()).collect();
        self.with_built_in_outside(
            CREATE_EVENT,
            "Put an event on the user's calendar.",
            tool_schema(&labels),
        )
    }
}

/// Lower case and accents folded.
fn fold(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(dictionary::key)
        .collect()
}

/// Words dropped around a calendar's name: "in my work calendar", "en mi calendario personal".
const CALENDAR_WORDS: [&str; 15] = [
    "my",
    "mi",
    "the",
    "el",
    "la",
    "calendar",
    "calendario",
    "in",
    "on",
    "to",
    "en",
    "al",
    "a",
    "de",
    "into",
];

/// The calendar's name as said, without the words around it, in the user's own case.
fn calendar_name(said: &str) -> String {
    said.split_whitespace()
        .filter(|w| !CALENDAR_WORDS.contains(&dictionary::key(w).as_str()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The account the event goes to (R-26). `named` is a [`calendar_name`].
fn pick<'a>(all: &[Calendar<'a>], named: Option<&str>) -> Result<Calendar<'a>, EventError> {
    // "my calendar" names no calendar: the default stands (review of PR 468).
    if let Some(name) = named.filter(|name| !name.is_empty()) {
        let wanted = fold(name);
        return all
            .iter()
            .find(|c| fold(&c.account.label) == wanted)
            .copied()
            .ok_or_else(|| EventError::UnknownCalendar(name.to_owned()));
    }
    if let Some(default) = all.iter().find(|c| c.account.default_events) {
        return Ok(*default);
    }
    let allowed: Vec<Calendar<'a>> = all.iter().filter(|c| c.allowed()).copied().collect();
    match allowed.as_slice() {
        [one] => Ok(*one),
        [] => all.first().copied().ok_or(EventError::NoAccount),
        _ => Err(EventError::NoDefault),
    }
}

/// A date, and a time when it has one, from an ISO value; any offset is ignored, since the
/// model is asked for the user's time zone (R-11).
pub(crate) fn parse_iso(value: &str) -> Option<(Date, Option<Time>)> {
    let part = |from: usize, to: usize| value.get(from..to)?.parse::<u8>().ok();
    let year: i32 = value.get(..4)?.parse().ok()?;
    let month = Month::try_from(part(5, 7)?).ok()?;
    let date = Date::from_calendar_date(year, month, part(8, 10)?).ok()?;
    if value.len() == 10 {
        return Some((date, None));
    }
    let time = Time::from_hms(part(11, 13)?, part(14, 16)?, 0).ok()?;
    Some((date, Some(time)))
}

/// The value a date check settles on: ours when we read every word, else the model's.
fn settled(check: &DateCheck) -> Option<(Date, Option<Time>)> {
    match check {
        DateCheck::Agree(ours) | DateCheck::WordsOnly(ours) | DateCheck::Disagree { ours, .. } => {
            parse_iso(ours)
        }
        DateCheck::ModelOnly(model) => parse_iso(model),
    }
}

/// "all day" or "todo el día", said.
fn all_day_said(words: &str) -> bool {
    dates::said_in("all day", words) || dates::said_in("todo el dia", words)
}

/// One spoken word as dates.rs reads it: lower case, accents folded, punctuation around it
/// dropped, a clock's ":" kept ("12:30").
fn word_key(word: &str) -> String {
    dictionary::key(word.trim_matches(|c: char| !(c.is_alphanumeric() || c == ':')))
}

/// The words of `text` as [`word_key`] gives them, with "p.m." and "p. m." as "pm": the reader would take
/// the hour before them and leave them out.
fn word_keys(text: &str) -> Vec<String> {
    let half = |w: &str| {
        let half = w.trim_start_matches(|c: char| c.is_ascii_digit() || c == ':');
        matches!(half, "a" | "p")
    };
    let mut keys: Vec<String> = Vec::new();
    for word in text.split_whitespace().map(word_key) {
        if let Some(start) = word.strip_suffix(".m").filter(|w| half(w)) {
            keys.push(format!("{start}m"));
        } else if word == "m"
            && let Some(last) = keys.last_mut().filter(|w| half(w))
        {
            last.push('m');
        } else if !word.is_empty() {
            keys.push(word);
        }
    }
    keys
}

/// `text` as the event's dates are read from it: "from 1" as "at 1" and "desde la una" as "a la
/// una", and with `all_day`, "all day" and "todo el día" left out. Split at spaces only, so a
/// clock's minutes stay (review of PR 468).
fn normal(text: &str, all_day: bool) -> String {
    let words = word_keys(text);
    let mut kept: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let rest: Vec<&str> = words[i..].iter().take(3).map(String::as_str).collect();
        match rest.as_slice() {
            ["all", "day", ..] if all_day => i += 2,
            ["todo", "el", "dia"] if all_day => i += 3,
            [first, ..] => {
                kept.push(match *first {
                    "from" => "at",
                    "desde" => "a",
                    other => other,
                });
                i += 1;
            }
            [] => break,
        }
    }
    kept.join(" ")
}

/// The longest run of `said`'s words that `dates.rs` reads whole as a day with a time, or a day
/// alone when `all_day`: the start when the model's words for it were not the user's
/// ("Thursday 1pm" for "on Thursday at one"). Never the model's value (review of PR 468).
fn read_from_words(
    said: &str,
    now: PrimitiveDateTime,
    rules: &DayRules,
    all_day: bool,
) -> Option<String> {
    longest(said, now, rules, |read| all_day || read.time.is_some())
}

/// The longest run of `said`'s words that `dates.rs` reads whole, as something that `fits`.
fn longest(
    said: &str,
    now: PrimitiveDateTime,
    rules: &DayRules,
    fits: impl Fn(dates::Said) -> bool,
) -> Option<String> {
    let words: Vec<&str> = said.split_whitespace().collect();
    for len in (1..=words.len().min(MAX_DATE_WORDS)).rev() {
        for window in words.windows(len) {
            let phrase = window.join(" ");
            if dates::resolve_on(&phrase, now, rules, Reading::Event).is_some_and(&fits) {
                return Some(phrase);
            }
        }
    }
    None
}

/// The day that `message` holds, and a time when it holds one too, wherever they stand in it (spec 922,
/// R-32a): read from what it says plainly, and with "from 5" read as "at 5" too, which may be no time. The
/// last is a time it holds with no day: "at five" is today or tomorrow.
pub(crate) fn day_said(
    message: &str,
    now: PrimitiveDateTime,
    rules: &DayRules,
) -> [Option<dates::Said>; 3] {
    let read = |phrase: &str| dates::resolve_on(phrase, now, rules, Reading::Event);
    let time_in = |said: &str| longest(said, now, rules, |read| read.time.is_some());
    let day_in = |said: &str| {
        let day = longest(said, now, rules, |read| read.time.is_none())?;
        // "tomorrow at five" is one phrase: with its day again it would be two days, so it stands alone.
        let both =
            time_in(said).and_then(|time| read(&format!("{day} {time}")).or_else(|| read(&time)));
        both.or_else(|| read(&day))
    };
    let loosely = super::remind::day_parts(&normal(message, false));
    let plainly = super::remind::day_parts(&word_keys(message).join(" "));
    let days = [plainly, loosely.clone()].map(|said| day_in(&said));
    let alone = match days[1] {
        None => time_in(&loosely).and_then(|time| read(&time)),
        Some(_) => None,
    };
    [days[0], days[1], alone]
}

/// Whether the user says that what starts at `start` ends at `end`: how long it is, in any message of the
/// chat, `his`, or in the last one the hour, "10" for 22:00 too, which for half a day or more could be the
/// one it starts at. A number alone is that hour only after "until" or "a las": "for 4 people" is not.
pub(crate) fn end_said(his: &[String], start: PrimitiveDateTime, end: PrimitiveDateTime) -> bool {
    let minutes = (end - start).whole_minutes();
    let on_clock = |time: Time| (time.hour() % 12, time.minute());
    let any = |message: &str, says: &dyn Fn(&str) -> bool| {
        let words = word_keys(message);
        (1..=MAX_DATE_WORDS).any(|len| words.windows(len).any(|run| says(&run.join(" "))))
    };
    let is_end = |said: &str| {
        let mut before = ["until ", "till ", "to ", "hasta "].into_iter();
        let until = before.find_map(|word| said.strip_prefix(word));
        let hour = until.map_or(said.to_owned(), |hour| format!("at {hour}"));
        let read = dates::resolve_as(&hour, start, Reading::Event).and_then(|at| at.time);
        let marked = said.split(' ').any(|w| matches!(w, "at" | "la" | "las"));
        (until.is_some() || !marked || said.starts_with("a "))
            && read.is_some_and(|time| on_clock(time) == on_clock(end.time()))
    };
    (minutes < 12 * 60 && his.last().is_some_and(|last| any(last, &is_end)))
        || his.iter().any(|m| any(m, &|m| length(m) == Some(minutes)))
}

/// The longest date phrase [`read_from_words`] looks for.
const MAX_DATE_WORDS: usize = 8;

/// A length said, in minutes: "for an hour", "45 minutes", "half an hour", "una hora y media",
/// "media hora".
pub(super) fn length(words: &str) -> Option<i64> {
    let tokens: Vec<String> = fold(words)
        .into_iter()
        .filter(|t| !matches!(t.as_str(), "for" | "durante" | "de"))
        .collect();
    let unit = |t: &str| match t {
        "minute" | "minutes" | "min" | "mins" | "minuto" | "minutos" => Some(1),
        "hour" | "hours" | "hora" | "horas" => Some(60),
        _ => None,
    };
    let t: Vec<&str> = tokens.iter().map(String::as_str).collect();
    match t.as_slice() {
        ["half", "an", "hour"] | ["media", "hora"] => Some(30),
        ["hora", "y", "media"] => Some(90),
        [n, u] => Some(dates::number(n)? * unit(u)?),
        [n, u, "and", "a", "half"] | [n, u, "y", "media"] => {
            let u = unit(u)?;
            Some(dates::number(n)? * u + u / 2)
        }
        _ => None,
    }
    .filter(|m| (1..=MAX_MINUTES).contains(m))
}

/// The end said, if it was said and can be read; `None` leaves the default length. The end's
/// words are read with the start as "now", so "until 3" ends the start's day, or the next when
/// 3 is not after the start.
fn end_of(args: &Value, words: &str, start: PrimitiveDateTime) -> Option<PrimitiveDateTime> {
    let said = args["end"]
        .as_str()
        .map(str::trim)
        .filter(|w| !w.is_empty() && dates::said_in(w, words))?;
    if let Some(minutes) = length(said) {
        return Some(start + Duration::minutes(minutes));
    }
    let bare: Vec<String> = normal(said, false)
        .split_whitespace()
        .filter(|t| !matches!(*t, "until" | "till" | "to" | "hasta"))
        .map(str::to_owned)
        .collect();
    // "at" lets a bare hour word count as one: "until three".
    let end = match dates::resolve_as(&format!("at {}", bare.join(" ")), start, Reading::Event) {
        Some(ours) => PrimitiveDateTime::new(ours.date, ours.time?),
        None => match parse_iso(args["end_iso"].as_str()?)? {
            (date, Some(time)) => PrimitiveDateTime::new(date, time),
            _ => return None,
        },
    };
    // At most a day long, as a length said is: a model's far end falls back to the default
    // (review of PR 468).
    (end > start && end - start <= Duration::minutes(MAX_MINUTES)).then_some(end)
}

const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
pub(crate) const SPANISH_MONTHS: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
];

/// "Thu 3 Dec".
pub(super) fn day_text(date: Date) -> String {
    let weekday = WEEKDAYS[date.weekday().number_days_from_monday() as usize];
    let month = MONTHS[u8::from(date.month()) as usize - 1];
    format!("{weekday} {} {month}", date.day())
}

pub(crate) fn clock_text(time: Time) -> String {
    format!("{:02}:{:02}", time.hour(), time.minute())
}

fn timed_text(
    (start, end): (PrimitiveDateTime, PrimitiveDateTime),
    first: &str,
    last: &str,
) -> String {
    let (from, to) = (clock_text(start.time()), clock_text(end.time()));
    if start.date() == end.date() {
        format!("{first}, {from}–{to}")
    } else {
        format!("{first}, {from} – {last}, {to}")
    }
}

fn day_and_year(date: Date, year: bool) -> String {
    match year {
        true => format!("{} {}", day_text(date), date.year()),
        false => day_text(date),
    }
}

/// When an event starts, where there is no room for [`past_or_coming_text`]: "Thu 3 Dec, 13:00", or
/// the day alone when it lasts all day, with the year when it is not `this_year`.
pub(crate) fn start_text(start: PrimitiveDateTime, all_day: bool, this_year: i32) -> String {
    let day = day_and_year(start.date(), start.year() != this_year);
    match all_day {
        true => day,
        false => format!("{day}, {}", clock_text(start.time())),
    }
}

/// "Thu 3 Dec, 13:00–13:30", "Thu 3 Dec, all day", or both days when it crosses midnight, for an event
/// of any year, as `this_year` sees it: another year is written, once
/// when both days are in it. An all-day event ends at the midnight after its last day.
pub(crate) fn past_or_coming_text(
    start: PrimitiveDateTime,
    end: PrimitiveDateTime,
    all_day: bool,
    this_year: i32,
) -> String {
    let end = if all_day {
        (end - Duration::SECOND).max(start)
    } else {
        end
    };
    let last = day_and_year(end.date(), end.year() != this_year);
    let one_day = start.date() == end.date();
    let said_after = !one_day && start.year() == end.year();
    let first = day_and_year(start.date(), start.year() != this_year && !said_after);
    match (all_day, one_day) {
        (true, true) => format!("{first}, all day"),
        (true, false) => format!("{first} – {last}, all day"),
        (false, _) => timed_text((start, end), &first, &last),
    }
}

/// [`past_or_coming_text`] for a new event, whose year the card says when it is another one.
fn when_text(when: &EventTime, this_year: i32) -> String {
    let (start, end, all_day) = match *when {
        EventTime::Timed { start, end } => (start, end, false),
        EventTime::AllDay(date) => {
            let next = date.next_day().unwrap_or(date);
            (date.midnight(), next.midnight(), true)
        }
    };
    past_or_coming_text(start, end, all_day, this_year)
}

/// The ISO value a date check's model side holds, as the card shows it.
fn model_text(model: &str, this_year: i32) -> String {
    match parse_iso(model) {
        Some((date, time)) => {
            let at = date.with_time(time.unwrap_or(Time::MIDNIGHT));
            start_text(at, time.is_none(), this_year)
        }
        None => model.to_owned(),
    }
}

fn iso(at: PrimitiveDateTime) -> String {
    let d = at.date();
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:00",
        d.year(),
        u8::from(d.month()),
        d.day(),
        at.hour(),
        at.minute()
    )
}

/// The local wall time `at` as an instant in `zone`.
fn instant(at: PrimitiveDateTime, zone: &dyn Zone) -> UtcDateTime {
    let since = at - at.date().with_time(Time::MIDNIGHT);
    let guess = local_midnight(at.date(), zone).to_utc() + since;
    at.assume_offset(zone.offset_at(guess)).to_utc()
}

/// The event's start and end as instants.
fn bounds(when: &EventTime, zone: &dyn Zone) -> (UtcDateTime, UtcDateTime) {
    match when {
        EventTime::Timed { start, end } => (instant(*start, zone), instant(*end, zone)),
        EventTime::AllDay(date) => {
            let next = date.next_day().unwrap_or(*date);
            (
                local_midnight(*date, zone).to_utc(),
                local_midnight(next, zone).to_utc(),
            )
        }
    }
}

/// The events of `account` in `events` that overlap `from..to`, earliest first, cancelled ones
/// left out.
fn overlapping(
    events: &[Event],
    account: &str,
    (from, to): (UtcDateTime, UtcDateTime),
    zone: &dyn Zone,
) -> Vec<Clash> {
    let mut found: Vec<&Event> = events
        .iter()
        .filter(|e| e.account == account && e.status.as_deref() != Some("cancelled"))
        .filter(|e| e.start < to && e.end > from)
        .collect();
    found.sort_by_key(|e| (e.start, e.id.clone()));
    found
        .into_iter()
        .map(|e| Clash {
            title: e.title.clone(),
            start: (!e.all_day).then(|| e.start.to_offset(zone.offset_at(e.start)).time()),
        })
        .collect()
}

/// The clashes from the cache when the event's days are all inside it (today to the end of the
/// 7th day after, spec 97 R-16), else [`Clashes::Checking`] for [`check_clashes`] to settle.
fn cached_clashes(
    cache: &dyn EventStore,
    account: &str,
    span: (UtcDateTime, UtcDateTime),
    now: UtcDateTime,
    zone: &dyn Zone,
) -> Clashes {
    let today = local_day(now, zone);
    let first = local_midnight(today, zone).to_utc();
    let last = today
        .checked_add(Duration::days(8))
        .map(|d| local_midnight(d, zone).to_utc());
    let inside = span.0 >= first && last.is_some_and(|last| span.1 <= last);
    if !inside {
        return Clashes::Checking;
    }
    // `between` asks for starts, and an event may start days before this one and still run
    // into it (a week-long all-day event): ask from the start of the epoch, which the cache's
    // retention keeps small, and let `overlapping` choose (review of PR 468).
    match cache.between(Some(account), UtcDateTime::UNIX_EPOCH, span.1) {
        Ok(events) => Clashes::Found(overlapping(&events, account, span, zone)),
        Err(_) => Clashes::NotChecked,
    }
}

/// A text of the model's, when it gave one.
fn field<'a>(args: &'a Value, key: &str) -> Option<&'a str> {
    args[key].as_str().map(str::trim).filter(|s| !s.is_empty())
}

/// The card's line, all of it, when the day is the model's ([`dates::unread_day`]).
const WORKED_OUT: &str = "Hyper worked out this day. Check it.";

/// When the user said the event is, how their words and the model's value for its start compare, and
/// whether the day is the model's ([`dates::unread_day`]).
fn said_time(
    args: &Value,
    words: &str,
    now: PrimitiveDateTime,
    rules: &DayRules,
) -> (Option<EventTime>, Option<DateCheck>, bool) {
    let all_day = all_day_said(words);
    let said = normal(words, all_day);
    let mut phrase = field(args, "when")
        .filter(|w| dates::said_in(w, words))
        .map(|w| normal(w, all_day));
    let check_of = |phrase: Option<&str>| {
        dates::check_one(
            phrase,
            field(args, "when_iso"),
            &said,
            now,
            rules,
            Reading::Event,
        )
    };
    let has_start = |check: &Option<DateCheck>| {
        check
            .as_ref()
            .and_then(settled)
            .is_some_and(|(_, time)| all_day || time.is_some())
    };
    let mut check = check_of(phrase.as_deref());
    if !has_start(&check) {
        // The model's words for the date were not the user's: read the user's own.
        if let Some(read) = read_from_words(&said, now, rules, all_day) {
            check = check_of(Some(&read));
            phrase = Some(read);
        }
    }
    let day = phrase.zip(check.as_ref()).and_then(|(phrase, check)| {
        let (phrase, said) = (dates::tokens(&phrase), dates::tokens(&said));
        dates::unread_day(&phrase, check, &said, At { now, rules }, Reading::Event)
    });
    let start = check.as_ref().and_then(settled);
    let start = start.map(|(date, time)| (day.map_or(date, |day| day.date), time));
    let when = match start {
        Some((date, _)) if all_day => Some(EventTime::AllDay(date)),
        Some((date, Some(time))) => {
            let start = PrimitiveDateTime::new(date, time);
            let end =
                end_of(args, words, start).unwrap_or(start + Duration::minutes(DEFAULT_MINUTES));
            Some(EventTime::Timed { start, end })
        }
        _ => None,
    };
    (when, check, day.is_some())
}

/// The plan for a valid `create_event` call (AC-13, AC-14). With [`Asked::Words`] a date, a calendar
/// or "all day" the model filled in counts only when the words hold it. `zone` comes with its IANA
/// name, for the write (B1): times are read in the Mac's zone and sent with no offset, which Google
/// would otherwise read in the account's zone. An empty name leaves Google's default. `cache` answers
/// the clashes for a day inside it; for a later day the plan says "Checking for clashes…" and
/// [`check_clashes`] makes the one read. Nothing is sent.
/// The date words are read by `rules`' day start as a task's are (spec 92, Day start; spec 27
/// R-11): at 00:25 "tomorrow" is the date the clock already shows.
#[allow(clippy::too_many_arguments)]
pub fn plan(
    args: &Value,
    asked: Asked<'_>,
    registry: &Registry,
    connectors: &Connectors,
    now: UtcDateTime,
    (zone, time_zone): (&dyn Zone, &str),
    cache: &dyn EventStore,
    rules: &DayRules,
) -> Result<EventPlan, EventError> {
    let all = calendars(registry, connectors);
    if all.is_empty() {
        return Err(EventError::NoAccount);
    }
    // The calendar counts only when the user named it; one that was found is said as they wrote it.
    let named = field(args, "calendar").and_then(|name| {
        let bare = calendar_name(name);
        match asked {
            Asked::Words(words) => dates::said_in(name, words).then_some(bare),
            Asked::Found(found) => {
                let mut messages = found.messages.iter().rev();
                messages.find_map(|said| dates::as_said(&bare, said))
            }
        }
    });
    let Calendar {
        account,
        connector,
        action,
    } = pick(&all, named.as_deref())?;
    if gate(connector, account, &action.tool).map_err(EventError::Refused)? != Gate::Confirm {
        // R-28: a write is never run without the card, even if a switch says read.
        return Err(EventError::Refused(format!(
            "{} must ask before it runs",
            action.tool
        )));
    }

    let local = now.to_offset(zone.offset_at(now));
    let local_now = PrimitiveDateTime::new(local.date(), local.time());
    let (when, check, models_day) = match asked {
        Asked::Words(words) => said_time(args, words, local_now, rules),
        Asked::Found(found) => (Some(found.when), None, false),
    };

    let mut call = Map::new();
    call.insert("calendarId".to_owned(), json!("primary"));
    call.insert("summary".to_owned(), args["title"].clone());
    match when {
        Some(EventTime::Timed { start, end }) => {
            call.insert("startTime".to_owned(), json!(iso(start)));
            call.insert("endTime".to_owned(), json!(iso(end)));
        }
        Some(EventTime::AllDay(date)) => {
            let next = date.next_day().unwrap_or(date);
            call.insert("startTime".to_owned(), json!(iso(date.midnight())));
            call.insert("endTime".to_owned(), json!(iso(next.midnight())));
            call.insert("allDay".to_owned(), json!(true));
        }
        None => {}
    }
    // A place only when said (R-24): one the model made up is dropped (review of PR 468).
    if let Asked::Words(words) = asked
        && let Some(place) = field(args, "location").filter(|p| dates::said_in(p, words))
    {
        call.insert("location".to_owned(), json!(place));
    }
    // No guests, so nobody is told (B1: the server's default notifies everyone).
    call.insert("notificationLevel".to_owned(), json!("NONE"));
    if !time_zone.is_empty() {
        call.insert("timeZone".to_owned(), json!(time_zone));
    }
    let arguments = Value::Object(call);

    let mut shown = preview(connector, account, &action.tool, &arguments);
    let when = when_sent(shown.arguments());
    let when_label = action
        .fields
        .iter()
        .find(|[key, _]| key == "startTime")
        .map_or_else(|| "When".to_owned(), |[_, label]| label.clone());
    let when_line = (
        when_label.clone(),
        match (&when, asked) {
            (None, _) => "Say a time".to_owned(),
            (Some(when), _) => when_text(when, local.year()),
        },
    );
    match shown
        .lines
        .iter()
        .position(|(label, _)| *label == when_label)
    {
        Some(at) => shown.lines[at] = when_line,
        None => shown.lines.insert(1.min(shown.lines.len()), when_line),
    }
    let after_when = shown
        .lines
        .iter()
        .position(|(label, _)| *label == when_label)
        .map_or(shown.lines.len(), |at| at + 1);
    let mut after = vec![("Calendar".to_owned(), shown.label().to_owned())];
    if let Asked::Found(found) = asked {
        after.extend_from_slice(found.lines);
    }
    shown.lines.splice(after_when..after_when, after);
    if let Some(DateCheck::Disagree { model, .. }) = &check
        && when.is_some()
    {
        shown.lines.push(if models_day {
            (WORKED_OUT.to_owned(), String::new())
        } else {
            let model = model_text(model, local.year());
            let read = format!("Read from your words; the Commands model had {model}");
            ("Check".to_owned(), read)
        });
    }
    let Some(when) = when else {
        return Err(EventError::NoTime(Box::new(shown)));
    };

    let span = bounds(&when, zone);
    let clashes = cached_clashes(cache, shown.account(), span, now, zone);
    let server = action
        .server
        .clone()
        .or_else(|| connector.servers.first().map(|s| s.id.clone()))
        .unwrap_or_default();
    Ok(EventPlan {
        connector: connector.id.clone(),
        server,
        tool: action.tool.clone(),
        preview: shown,
        clashes,
    })
}

/// Settles a plan's [`Clashes::Checking`] with one `list_events` read of the event's days on
/// the account's calendar (R-27): the overlapping events, or "Clashes not checked" when the
/// read fails or takes more than [`CLASH_LIMIT`]. Any other state comes back as it is, with no
/// call. The caller shows the card first and fills the line in when this answers.
pub async fn check_clashes<C: ToolCaller>(
    caller: &C,
    plan: &EventPlan,
    registry: &Registry,
    now: UtcDateTime,
    zone: &(dyn Zone + Sync),
) -> Clashes {
    if plan.clashes != Clashes::Checking {
        return plan.clashes.clone();
    }
    let Some(pull) = registry.get(&plan.connector).and_then(|c| {
        c.pulls
            .iter()
            .find(|p| p.into == "events" && p.server == plan.server)
    }) else {
        return Clashes::NotChecked;
    };
    let Some(when) = plan.when() else {
        return Clashes::NotChecked;
    };
    let (span, account) = (bounds(&when, zone), plan.preview.account());
    let first = local_day(span.0, zone);
    let last = local_day(span.1 - Duration::seconds(1), zone);
    let Some(after) = last.next_day() else {
        return Clashes::NotChecked;
    };
    let read = sync::fetch_range(caller, account, pull, first, after, now, zone);
    match tokio::time::timeout(CLASH_LIMIT, read).await {
        Ok(Ok(events)) => Clashes::Found(overlapping(&events, account, span, zone)),
        _ => Clashes::NotChecked,
    }
}

#[cfg(test)]
mod tests {
    use time::macros::{date, datetime};

    use super::*;

    /// Spec 922, R-32: a whole day is one from midnight to the next. Anything else marked as one is no time the
    /// card can say.
    #[test]
    fn a_whole_day_goes_from_midnight_to_midnight() {
        let thursday = Some(EventTime::AllDay(date!(2027 - 01 - 07)));
        for (start, end, when) in [
            ("2027-01-07T00:00", "2027-01-08T00:00", thursday),
            ("2027-01-07T00:00", "2027-01-07T18:00", None),
            ("2027-01-07T00:00", "2027-01-09T00:00", None),
            ("2027-01-07T09:00", "2027-01-08T00:00", None),
        ] {
            let sent = json!({"startTime": start, "endTime": end, "allDay": true});
            assert_eq!(when_sent(&sent), when, "{start}, {end}");
        }
    }

    /// Spec 922, AC-24a (R-32a): an hour said with no length is the end of an event shorter than half a day.
    /// From twelve hours it may be the one it starts at.
    #[test]
    fn an_hour_alone_ends_no_event_of_half_a_day() {
        let his = ["Dinner with Nora until 10".to_owned()];
        let end = datetime!(2027-01-07 22:00);
        for (start, said) in [
            (datetime!(2027-01-07 10:01), true),
            (datetime!(2027-01-07 10:00), false),
            (datetime!(2027-01-07 09:59), false),
        ] {
            assert_eq!(end_said(&his, start, end), said, "{start}");
        }
    }
}
