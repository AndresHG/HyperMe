//! The agent's calendar (specs/922-hyper-agent, R-14, R-16, R-21): one read, over the calendar
//! pull's own tool, of every account that has the calendar on. The model gives words and days;
//! every page is read, and what it gets back is each event's title and times and the names of the
//! people invited ([`invited`]: never an address), with a mark it writes beside what it uses.

use std::time::Duration;

use futures_util::future::BoxFuture;
use serde_json::{Value, json};
use time::{Date, OffsetDateTime, PrimitiveDateTime, Time, UtcDateTime};

use super::access::{Cleared, Piece, READ_LIMIT, Source};
use super::label::Used;
use super::seen::{AROUND, Begins, Seen, one_line, plain_brackets};
use crate::commands::event::{open_link, past_or_coming_text, start_text};
use crate::commands::tools::Tool;
use crate::people::invited;
use crate::registry::{Connector, Pull};
use crate::schedule::Zone;
use crate::sync::{self, FoundEvent, SyncError, TOOK_TOO_LONG, ToolCaller};

/// The read's name for the model.
pub const READ_CALENDAR: &str = "read_calendar";

/// The longest one account may take, so a slow one never costs what the others found: a read as a
/// whole ends when the request's reads do (R-9).
const ACCOUNT_LIMIT: Duration = Duration::from_secs(8);

/// A read of one account, of its calendar or its mail, which ends in its time.
pub(super) async fn in_time<T>(
    read: impl Future<Output = Result<T, SyncError>>,
) -> Result<T, SyncError> {
    let read = tokio::time::timeout(ACCOUNT_LIMIT, read).await;
    read.unwrap_or_else(|_| Err(TOOK_TOO_LONG.into()))
}

/// `Thu 2026-12-17`, as the model gets a day.
pub(super) fn day(at: Date) -> String {
    let weekday = at.weekday().to_string();
    format!("{} {at}", &weekday[..3])
}

/// `10:05`, as the model gets a time.
pub(super) fn clock(at: Time) -> String {
    format!("{:02}:{:02}", at.hour(), at.minute())
}

/// The periods the model may choose, each with the days it starts before today and the days it ends
/// after it; `None`: it ends now. A choice of ours costs no word in the check (R-19); a date is one.
const PERIODS: [(&str, i64, Option<i64>); 11] = [
    ("today", 0, Some(0)),
    ("yesterday", 1, Some(-1)),
    ("tomorrow", -1, Some(1)),
    ("past_week", 7, None),
    ("next_week", 0, Some(7)),
    ("past_month", 31, None),
    ("next_month", 0, Some(31)),
    ("past_3_months", 92, None),
    ("next_3_months", 0, Some(92)),
    ("past_2_years", 731, None),
    ("next_year", 0, Some(366)),
];

/// More of them: the next of each, today counted.
const WEEKDAYS: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

/// The days `period` starts before `today` and ends after it, as in [`PERIODS`].
fn period_of(period: &str, today: Date) -> Option<(i64, Option<i64>)> {
    if let Some((_, before, after)) = PERIODS.iter().find(|(name, ..)| *name == period) {
        return Some((*before, *after));
    }
    let weekday = WEEKDAYS.iter().position(|name| *name == period)?;
    let days = weekday as i64 - i64::from(today.weekday().number_days_from_monday());
    let ahead = days.rem_euclid(7);
    Some((-ahead, Some(ahead)))
}

/// The calendar pull of `connector`, and the read the model is offered over its tool.
pub fn read_of(connector: &Connector) -> Option<(&Pull, Tool)> {
    let pull = connector.pulls.iter().find(|p| p.into == "events")?;
    let day = |what: &str, pattern: &str| json!({"type": "string", "pattern": pattern, "description": what});
    let periods = PERIODS.iter().map(|(name, ..)| *name).chain(WEEKDAYS);
    let periods: Vec<&str> = periods.collect();
    let tool = Tool::read_over(
        &connector.id,
        &pull.tool,
        READ_CALENDAR,
        "The user's calendar: the events of a range of days, with their titles and times and the names \
of the people invited. With words, only the events that hold every one of them in their title, description, place or \
guests. An invitation the user declined is left out. Give a period, or from and to only for days \
the user names. For the last time something happened, give words and past_2_years; the newest comes \
first.",
        json!({
            "type": "object",
            "properties": {
                "words": {"type": "string", "minLength": 1, "maxLength": 100,
                    "description": "The fewest words that find it, such as a person's name. Leave it out for every event of the days."},
                "period": {"type": "string", "enum": periods,
                    "description": "The days, counted from today, which is in all but yesterday and tomorrow. A weekday is the next one, today if it is that day."},
                "from": day("The first day, as YYYY-MM-DD.", r"^\d{4}-\d{2}-\d{2}$"),
                "to": day("The last day, included, as YYYY-MM-DD, or \"now\" for events that have started already. Leave it out for one day.",
                    r"^(now|\d{4}-\d{2}-\d{2})$"),
            },
            "additionalProperties": false,
        }),
    )?;
    Some((pull, tool))
}

/// One account whose calendar is on.
#[derive(Debug)]
pub struct Account<C> {
    /// `google:personal`.
    pub id: String,
    /// The name the user gave it. It is shown to him, and never sent to a model.
    pub label: String,
    /// `None` when it cannot be asked at all, such as one that needs a new sign-in.
    pub caller: Option<C>,
}

/// The calendar as a [`Source`] for one request, and what its reads found.
pub struct Calendar<'a, C> {
    /// Both from [`read_of`].
    pub pull: &'a Pull,
    pub tool: Tool,
    pub accounts: Vec<Account<C>>,
    pub now: UtcDateTime,
    /// The day the periods count from, the to-dos' own: before the day start it is the one before.
    pub today: Date,
    pub zone: &'a (dyn Zone + Sync),
    /// Hears each step as it starts, with the exact words searched for (R-21).
    pub step: &'a (dyn Fn(&str) + Sync),
    pub seen: &'a Seen,
}

impl<C> std::fmt::Debug for Calendar<'_, C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Calendar")
            .field("accounts", &self.accounts.len())
            .finish_non_exhaustive()
    }
}

/// A read of one account that has not answered.
#[derive(Debug)]
pub(super) struct Unread {
    /// The account's name.
    pub(super) account: String,
    words: Option<String>,
    from: Date,
    to: OffsetDateTime,
}

impl Unread {
    /// Whether an answer to `asked` holds all that this read asked for.
    fn covered(&self, asked: &Asked) -> bool {
        let words = |words: &Option<String>| words.as_deref().map(str::to_lowercase);
        // The check may have written the same words in small letters.
        words(&self.words) == words(&asked.words) && asked.from <= self.from && self.to <= asked.to
    }
}

/// What the model asked for.
struct Asked {
    /// As they are searched for and shown: on one line, so no step can hold a line of its own.
    words: Option<String>,
    from: Date,
    /// Midnight after the last day, or now.
    to: OffsetDateTime,
}

impl<C: ToolCaller + Sync> Calendar<'_, C> {
    fn asked(&self, arguments: &Value) -> Result<Asked, &'static str> {
        let day = |name: &str| sync::day_of(arguments[name].as_str().unwrap_or_default());
        let now = self.now.to_offset(self.zone.offset_at(self.now));
        let given = |name: &str| !arguments[name].is_null();
        // The check may write it as he did (R-19).
        let is_now = |to: &str| to.eq_ignore_ascii_case("now");
        let period = arguments["period"].as_str();
        let period = period.and_then(|period| period_of(period, self.today));
        // `None` ends now.
        let (from, last) = match period {
            Some(_) if given("from") || given("to") => {
                return Err("give a period, or from and to, not both");
            }
            Some((before, after)) => {
                let days = time::Duration::days;
                let last = after.map(|after| self.today + days(after));
                (self.today - days(before), last)
            }
            None if !given("from") => return Err("give a period, or from"),
            None => {
                let from = day("from").ok_or("from is not a day that exists")?;
                let last = match given("to") {
                    false => Some(from),
                    true if arguments["to"].as_str().is_some_and(is_now) => None,
                    true => Some(day("to").ok_or("to is not a day that exists")?),
                };
                (from, last)
            }
        };
        let to = match last {
            None => now,
            Some(last) => {
                let after = last.next_day().ok_or("to is too far away")?;
                sync::local_midnight(after, self.zone)
            }
        };
        if sync::local_midnight(from, self.zone) >= to {
            return Err("from is after to");
        }
        let words = arguments["words"].as_str().map(one_line);
        Ok(Asked {
            words: words.filter(|w| !w.is_empty()),
            from,
            to,
        })
    }

    async fn search(
        &self,
        account: &Account<C>,
        asked: &Asked,
    ) -> Result<sync::FoundEvents, SyncError> {
        let caller = account.caller.as_ref().ok_or(SyncError::SignInAgain)?;
        let search = sync::search_events(
            caller,
            &account.id,
            self.pull,
            asked.words.as_deref(),
            (asked.from, asked.to),
            self.now,
            self.zone,
        );
        in_time(search).await
    }

    /// When an event is, in the user's time zone, as the model gets it.
    fn when(&self, found: &FoundEvent) -> String {
        let local = |at: UtcDateTime| at.to_offset(self.zone.offset_at(at));
        let (start, end) = (local(found.event.start), local(found.event.end));
        if found.event.all_day {
            // The end of an all-day event is the midnight after its last day.
            let last = end - time::Duration::SECOND;
            return if last.date() > start.date() {
                format!("{} to {}, all day", day(start.date()), day(last.date()))
            } else {
                format!("{}, all day", day(start.date()))
            };
        }
        let until = if end.date() == start.date() {
            clock(end.time())
        } else {
            format!("{} {}", day(end.date()), clock(end.time()))
        };
        let starts = clock(start.time());
        format!("{} {starts} to {until}", day(start.date()))
    }

    /// When an event is, and when it starts, in the user's time zone, as he reads them, and that start.
    fn shown_when(&self, found: &FoundEvent) -> (String, String, Begins) {
        let local = |at: UtcDateTime| {
            let at = at.to_offset(self.zone.offset_at(at));
            PrimitiveDateTime::new(at.date(), at.time())
        };
        let (start, end) = (local(found.event.start), local(found.event.end));
        let (all_day, year) = (found.event.all_day, local(self.now).year());
        (
            past_or_coming_text(start, end, all_day, year),
            start_text(start, all_day, year),
            (start, all_day),
        )
    }

    /// The list for the model, each event with its mark, and whether it is all of them.
    fn list(&self, events: &[FoundEvent]) -> (Vec<Piece>, bool) {
        let mut found = self.seen.found();
        let (mut list, mut length) = (Vec::new(), 0);
        for event in events {
            let (when, starts, begins) = self.shown_when(event);
            let item = Used {
                source: event.event.account.clone(),
                id: event.event.id.clone(),
                title: one_line(&event.event.title),
                when,
                starts,
                page: event
                    .page
                    .as_ref()
                    .and_then(|page| open_link(&json!({ "htmlLink": page }))),
            };
            let mark = found.number(&item);
            let title = plain_brackets(&item.title);
            let mut line = format!("[e{mark}] {}: {title}\n", self.when(event));
            // On a line of its own, which no title can write.
            if let Some(names) = invited(&event.event.attendees) {
                line.push_str(&format!("  Invited: {names}\n"));
            }
            length += line.chars().count();
            if length > READ_LIMIT - AROUND {
                return (list, false);
            }
            list.push(Piece::Read {
                source: item.source.clone(),
                text: line,
                // The model gets the mark, never an id of the calendar's.
                ids: Vec::new(),
            });
            found.begins.push((mark, begins));
            found.give(item);
        }
        (list, true)
    }

    async fn look(&self, places: Vec<Cleared>) -> Result<Vec<Piece>, &'static str> {
        const NONE: &str = "no calendar could be read";
        let mut reads: Vec<(&Account<C>, Asked)> = Vec::with_capacity(places.len());
        for place in &places {
            if let Some(account) = self.accounts.iter().find(|a| a.id == place.source()) {
                reads.push((account, self.asked(place.arguments())?));
            }
        }
        // The days are the same in every account; the words may be spelled in another way.
        let days = reads.first().map(|(_, asked)| (asked.from, asked.to));
        let (from, to) = days.ok_or(NONE)?;
        let mut shown: Vec<String> = Vec::new();
        for (_, asked) in &reads {
            let words = asked.words.as_deref().unwrap_or_default().to_lowercase();
            if !shown.contains(&words) {
                (self.step)(&match &asked.words {
                    Some(words) => format!("Looking at your calendar: {words}"),
                    None => "Looking at your calendar".to_owned(),
                });
                shown.push(words);
            }
        }
        // Unread until it answers: a read dropped at the request's limit is named too (R-14).
        let unread = reads.iter().map(|(account, asked)| Unread {
            account: account.label.clone(),
            words: asked.words.clone(),
            from: asked.from,
            to: asked.to,
        });
        self.seen.found().unread.extend(unread);
        let mut searches = Vec::with_capacity(reads.len());
        for (account, asked) in &reads {
            searches.push(self.search(account, asked));
        }
        let results = futures_util::future::join_all(searches).await;

        let (mut events, mut whole, mut failed) = (Vec::new(), true, 0);
        let mut unreadable = 0;
        for ((account, asked), result) in reads.iter().zip(results) {
            match result {
                Ok(found) => {
                    whole &= found.whole;
                    unreadable += found.unreadable;
                    events.extend(found.events);
                    let mut seen = self.seen.found();
                    seen.answered = true;
                    seen.unreadable |= found.unreadable > 0;
                    seen.unread
                        .retain(|u| u.account != account.label || !u.covered(asked));
                }
                Err(error) => {
                    failed += 1;
                    // The kind only: the words may quote what the service answered (R-18).
                    let kind = sync::error_kind(&error);
                    tracing::warn!(kind, "the agent could not read a calendar");
                }
            }
        }
        if failed == reads.len() {
            return Err(NONE);
        }
        // As each account was asked, so a list too long to send loses the same end.
        let from = sync::local_midnight(from, self.zone);
        events.sort_by_key(|e: &FoundEvent| e.event.start);
        if sync::newest_first(from, to, self.now) {
            events.reverse();
        }
        let (list, all) = self.list(&events);
        whole &= all;
        tracing::info!(
            accounts = reads.len(),
            failed,
            events = events.len(),
            whole,
            "the agent read the calendar"
        );
        let searched = reads.iter().any(|(_, asked)| asked.words.is_some());
        let mut pieces = vec![Piece::Ours(match (events.is_empty(), searched) {
            (true, _) => "No event found. Only the main calendar of each account was searched.\n",
            (false, false) => "Events:\n",
            (false, true) => {
                "Events with those words in their title, description, place or guests (which one \
                 is not said):\n"
            }
        })];
        pieces.extend(list);
        if !whole {
            self.seen.found().part = true;
            pieces.push(Piece::Ours("There are more events than these.\n"));
        }
        if unreadable > 0 {
            pieces.push(Piece::Ours("Some events could not be read.\n"));
        }
        if failed > 0 {
            pieces.push(Piece::Ours(
                "Another calendar of the user's could not be read.\n",
            ));
        }
        Ok(pieces)
    }
}

impl<C: ToolCaller + Sync> Source for Calendar<'_, C> {
    fn tool(&self) -> &Tool {
        &self.tool
    }

    fn goes_to(&self, arguments: &Value) -> Result<Vec<String>, &'static str> {
        self.asked(arguments)?;
        Ok(self.accounts.iter().map(|a| a.id.clone()).collect())
    }

    fn read(&self, places: Vec<Cleared>) -> BoxFuture<'_, Result<Vec<Piece>, &'static str>> {
        Box::pin(self.look(places))
    }
}
