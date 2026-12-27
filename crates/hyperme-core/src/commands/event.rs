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

use super::dates::{self, DateCheck, Reading};
use super::tools::{ToolRegistry, object, text, when};
use crate::actions::{Gate, Preview, gate, preview};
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
const MAX_MINUTES: i64 = 24 * 60;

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
    NoTime(Preview),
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
                .map(|clash| match clash.start {
                    Some(t) => format!(
                        "Overlaps with \"{}\" {:02}:{:02}",
                        clash.title,
                        t.hour(),
                        t.minute()
                    ),
                    None => format!("Overlaps with \"{}\" all day", clash.title),
                })
                .collect(),
        }
    }
}

/// An event ready for its card: where it goes, the one call ↵ makes, and what the card shows.
#[derive(Debug, Clone, PartialEq)]
pub struct EventPlan {
    /// The account, such as `google:work`.
    pub account: String,
    /// Its label, such as "work".
    pub label: String,
    pub connector: String,
    pub server: String,
    pub tool: String,
    /// The arguments of the one call: never attendees (CAL-6).
    pub arguments: Value,
    pub preview: Preview,
    pub when: EventTime,
    pub clashes: Clashes,
}

impl EventPlan {
    /// The plan with the Mac's IANA time zone in the write (B1): the plan reads times in the
    /// Mac's zone and sends them with no offset, which Google would otherwise read in the
    /// account's zone. An empty name leaves Google's default. The card does not change.
    pub fn in_zone(mut self, iana: &str) -> EventPlan {
        if let (false, Value::Object(call)) = (iana.is_empty(), &mut self.arguments) {
            call.insert("timeZone".to_owned(), json!(iana));
        }
        self
    }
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

/// The account the event goes to (R-26).
fn pick<'a>(all: &[Calendar<'a>], named: Option<&str>) -> Result<Calendar<'a>, EventError> {
    // "my calendar" names no calendar: the default stands (review of PR 468).
    let named = named.map(calendar_name).filter(|name| !name.is_empty());
    if let Some(name) = named {
        let wanted = fold(&name);
        return all
            .iter()
            .find(|c| fold(&c.account.label) == wanted)
            .copied()
            .ok_or(EventError::UnknownCalendar(name));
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
fn parse_iso(value: &str) -> Option<(Date, Option<Time>)> {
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

/// `text` as the event's dates are read from it: "from 1" as "at 1" and "desde la una" as "a la
/// una", and with `all_day`, "all day" and "todo el día" left out. Split at spaces only, so a
/// clock's minutes stay (review of PR 468).
fn normal(text: &str, all_day: bool) -> String {
    let words: Vec<String> = text
        .split_whitespace()
        .map(word_key)
        .filter(|w| !w.is_empty())
        .collect();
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
    let words: Vec<&str> = said.split_whitespace().collect();
    for len in (1..=words.len().min(MAX_DATE_WORDS)).rev() {
        for window in words.windows(len) {
            let phrase = window.join(" ");
            let fits = dates::resolve_on(&phrase, now, rules, Reading::Event)
                .is_some_and(|read| all_day || read.time.is_some());
            if fits {
                return Some(phrase);
            }
        }
    }
    None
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

/// "Thu 3 Dec".
pub(super) fn day_text(date: Date) -> String {
    let weekday = WEEKDAYS[date.weekday().number_days_from_monday() as usize];
    let month = MONTHS[u8::from(date.month()) as usize - 1];
    format!("{weekday} {} {month}", date.day())
}

pub(super) fn clock_text(time: Time) -> String {
    format!("{:02}:{:02}", time.hour(), time.minute())
}

/// "Thu 3 Dec, 13:00–13:30", "Thu 3 Dec, all day", or both days when it crosses midnight.
pub fn when_text(when: &EventTime) -> String {
    match when {
        EventTime::AllDay(date) => format!("{}, all day", day_text(*date)),
        EventTime::Timed { start, end } => timed_text(
            (*start, *end),
            &day_text(start.date()),
            &day_text(end.date()),
        ),
    }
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

/// [`when_text`] for an event of any year, as `this_year` sees it: another year is written, once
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

/// The ISO value a date check's model side holds, as the card shows it.
fn model_text(model: &str) -> String {
    match parse_iso(model) {
        Some((date, Some(time))) => format!("{}, {}", day_text(date), clock_text(time)),
        Some((date, None)) => day_text(date),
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

/// The plan for a valid `create_event` call (AC-13, AC-14). `words` is what the user said,
/// the name stripped: a date, a calendar or "all day" the model filled in counts only when the
/// words hold it. `cache` answers the clashes for a day inside it; for a later day the plan
/// says "Checking for clashes…" and [`check_clashes`] makes the one read. Nothing is sent.
/// The date words are read by `rules`' day start as a task's are (spec 92, Day start; spec 27
/// R-11): at 00:25 "tomorrow" is the date the clock already shows.
#[allow(clippy::too_many_arguments)]
pub fn plan(
    args: &Value,
    words: &str,
    registry: &Registry,
    connectors: &Connectors,
    now: UtcDateTime,
    zone: &dyn Zone,
    cache: &dyn EventStore,
    rules: &DayRules,
) -> Result<EventPlan, EventError> {
    let all = calendars(registry, connectors);
    if all.is_empty() {
        return Err(EventError::NoAccount);
    }
    let field = |key: &str| args[key].as_str().map(str::trim).filter(|s| !s.is_empty());
    let named = field("calendar").filter(|name| dates::said_in(name, words));
    let Calendar {
        account,
        connector,
        action,
    } = pick(&all, named)?;
    if gate(connector, account, &action.tool).map_err(EventError::Refused)? != Gate::Confirm {
        // R-28: a write is never run without the card, even if a switch says read.
        return Err(EventError::Refused(format!(
            "{} must ask before it runs",
            action.tool
        )));
    }

    let local = now.to_offset(zone.offset_at(now));
    let local_now = PrimitiveDateTime::new(local.date(), local.time());
    let all_day = all_day_said(words);
    let said = normal(words, all_day);
    let start_words = field("when")
        .filter(|w| dates::said_in(w, words))
        .map(|w| normal(w, all_day));
    let check_of = |phrase: Option<&str>| {
        dates::check_one(
            phrase,
            field("when_iso"),
            &said,
            local_now,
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
    let mut check = check_of(start_words.as_deref());
    if !has_start(&check) {
        // The model's words for the date were not the user's: read the user's own.
        if let Some(phrase) = read_from_words(&said, local_now, rules, all_day) {
            check = check_of(Some(&phrase));
        }
    }
    let start = check.as_ref().and_then(settled);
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
    if let Some(place) = field("location").filter(|place| dates::said_in(place, words)) {
        call.insert("location".to_owned(), json!(place));
    }
    // No guests, so nobody is told (B1: the server's default notifies everyone).
    call.insert("notificationLevel".to_owned(), json!("NONE"));
    let arguments = Value::Object(call);

    let mut shown = preview(connector, account, &action.tool, &arguments);
    let when_label = action
        .fields
        .iter()
        .find(|[key, _]| key == "startTime")
        .map_or_else(|| "When".to_owned(), |[_, label]| label.clone());
    let when_line = (
        when_label.clone(),
        when.as_ref()
            .map_or_else(|| "Say a time".to_owned(), when_text),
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
    shown
        .lines
        .insert(after_when, ("Calendar".to_owned(), account.label.clone()));
    if let Some(DateCheck::Disagree { model, .. }) = &check
        && when.is_some()
    {
        shown.lines.push((
            "Check".to_owned(),
            format!(
                "Read from your words; the Commands model had {}",
                model_text(model)
            ),
        ));
    }
    let Some(when) = when else {
        return Err(EventError::NoTime(shown));
    };

    let span = bounds(&when, zone);
    let clashes = cached_clashes(cache, &account.id(), span, now, zone);
    let server = action
        .server
        .clone()
        .or_else(|| connector.servers.first().map(|s| s.id.clone()))
        .unwrap_or_default();
    Ok(EventPlan {
        account: account.id(),
        label: account.label.clone(),
        connector: connector.id.clone(),
        server,
        tool: action.tool.clone(),
        arguments,
        preview: shown,
        when,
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
    let span = bounds(&plan.when, zone);
    let first = local_day(span.0, zone);
    let last = local_day(span.1 - Duration::seconds(1), zone);
    let Some(after) = last.next_day() else {
        return Clashes::NotChecked;
    };
    let read = sync::fetch_range(caller, &plan.account, pull, first, after, now, zone);
    match tokio::time::timeout(CLASH_LIMIT, read).await {
        Ok(Ok(events)) => Clashes::Found(overlapping(&events, &plan.account, span, zone)),
        _ => Clashes::NotChecked,
    }
}
