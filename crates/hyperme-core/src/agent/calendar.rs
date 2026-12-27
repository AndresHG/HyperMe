//! The agent's calendar (specs/922-hyper-agent, R-14, R-16, R-21): one read, over the calendar
//! pull's own tool, of every account that has the calendar on. The model gives words and days;
//! every page is read, and what it gets back is each event's title and times, with a mark it
//! writes beside what it uses. Attendees never go to a model (the preset's rule, #353): a search
//! by a person's name says that the events match, not who is in them.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use futures_util::future::BoxFuture;
use serde_json::{Value, json};
use time::{Date, OffsetDateTime, PrimitiveDateTime, UtcDateTime};

use super::access::{Cleared, Piece, READ_LIMIT, Source};
use super::label::Used;
use crate::commands::event::{open_link, past_or_coming_text, start_text};
use crate::commands::tools::Tool;
use crate::registry::{Connector, Pull};
use crate::schedule::Zone;
use crate::sync::{self, FoundEvent, SyncError, TOOK_TOO_LONG, ToolCaller};

/// The read's name for the model.
pub const READ_CALENDAR: &str = "read_calendar";

/// The longest one account may take, so a slow one never costs what the others found: a read as a
/// whole ends when the request's reads do (R-9).
const ACCOUNT_LIMIT: Duration = Duration::from_secs(8);

/// Left of a read's characters for what is said around the list.
const AROUND: usize = 600;

/// The longest title kept and sent, so one never takes the place of the events after it.
const TITLE_LIMIT: usize = 200;

/// The periods the model may choose, each with the days it starts before today and the days it ends
/// after it; `None`: it ends now. A choice of ours costs no word in the check (R-19); a date is one.
const PERIODS: [(&str, i64, Option<i64>); 9] = [
    ("today", 0, Some(0)),
    ("past_week", 7, None),
    ("next_week", 0, Some(7)),
    ("past_month", 31, None),
    ("next_month", 0, Some(31)),
    ("past_3_months", 92, None),
    ("next_3_months", 0, Some(92)),
    ("past_2_years", 731, None),
    ("next_year", 0, Some(366)),
];

/// The calendar pull of `connector`, and the read the model is offered over its tool.
pub fn read_of(connector: &Connector) -> Option<(&Pull, Tool)> {
    let pull = connector.pulls.iter().find(|p| p.into == "events")?;
    let day = |what: &str, pattern: &str| json!({"type": "string", "pattern": pattern, "description": what});
    let periods = PERIODS.map(|(name, ..)| name);
    let tool = Tool::read_over(
        &connector.id,
        &pull.tool,
        READ_CALENDAR,
        "The user's calendar: the events of a range of days, with their titles and times. With \
words, only the events that hold every one of them in their title, description, place or \
guests. An invitation the user declined is left out. Give a period, or from and to only for days \
the user names. For the last time something happened, give words and past_2_years; the newest comes \
first.",
        json!({
            "type": "object",
            "properties": {
                "words": {"type": "string", "minLength": 1, "maxLength": 100,
                    "description": "The fewest words that find it, such as a person's name. Leave it out for every event of the days."},
                "period": {"type": "string", "enum": periods,
                    "description": "The days, counted from today, which is in all of them."},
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
    pub zone: &'a (dyn Zone + Sync),
    /// Hears each step as it starts, with the exact words searched for (R-21).
    pub step: &'a (dyn Fn(&str) + Sync),
    pub seen: Seen,
}

impl<C> std::fmt::Debug for Calendar<'_, C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Calendar")
            .field("accounts", &self.accounts.len())
            .finish_non_exhaustive()
    }
}

/// What the reads of one request found, for the answer.
#[derive(Debug, Default)]
pub struct Seen(Mutex<Found>);

#[derive(Debug, Default)]
struct Found {
    /// Each event given to the model, once; its mark is its place here, from 1.
    items: Vec<Used>,
    /// A calendar answered.
    answered: bool,
    /// The reads of each account that did not end well. One starts here and leaves when
    /// it succeeds, or another for the same words that covers its days.
    unread: Vec<Unread>,
    /// An event came without what an event needs.
    unreadable: bool,
    /// A list was longer than what was read or sent.
    part: bool,
}

/// A read of one account that has not answered.
#[derive(Debug)]
struct Unread {
    /// The account's name.
    account: String,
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

impl Seen {
    fn found(&self) -> std::sync::MutexGuard<'_, Found> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The accounts that could not be read, or whose read was cut short, each once.
    pub fn failed(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for unread in &self.found().unread {
            if !names.contains(&unread.account) {
                names.push(unread.account.clone());
            }
        }
        names
    }

    /// Whether the calendars were read and held no event.
    pub fn nothing(&self) -> bool {
        let found = self.found();
        found.answered && found.items.is_empty()
    }

    /// Whether some event could not be read (R-14).
    pub fn unreadable(&self) -> bool {
        self.found().unreadable
    }

    /// Whether a read gave only part of a list (R-14).
    pub fn part(&self) -> bool {
        self.found().part
    }

    /// `text` without the marks the model wrote (`[e2]`), and the items they name, each once and
    /// in the order of the text. A mark that names nothing read goes too.
    pub fn used(&self, text: &str) -> (String, Vec<Used>) {
        let found = self.found();
        let mut out = String::with_capacity(text.len());
        let mut used: Vec<Used> = Vec::new();
        let mut rest = text;
        while let Some(at) = rest.find('[') {
            let marks = rest[at + 1..]
                .split_once(']')
                .and_then(|(inside, after)| marks(inside).map(|marks| (marks, after)));
            let Some((marks, after)) = marks else {
                out.push_str(&rest[..=at]);
                rest = &rest[at + 1..];
                continue;
            };
            out.push_str(rest[..at].trim_end_matches(' '));
            for item in marks
                .into_iter()
                .filter_map(|n| found.items.get(n.checked_sub(1)?))
            {
                if !used.contains(item) {
                    used.push(item.clone());
                }
            }
            rest = after;
        }
        out.push_str(rest);
        (out.trim().to_owned(), used)
    }
}

/// `text`, an answer cut anywhere, without the mark it was cut in: `[`, `[e1` or `[e1, e`.
pub(super) fn without_cut_mark(text: &str) -> &str {
    let cut = |mark: &str| {
        let mark = mark.trim();
        mark.is_empty()
            || mark
                .strip_prefix('e')
                .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()))
    };
    match text.rsplit_once('[') {
        Some((before, inside)) if inside.split(',').all(cut) => before,
        _ => text,
    }
}

/// The numbers of `e1, e2`, when that is all `inside` holds.
fn marks(inside: &str) -> Option<Vec<usize>> {
    inside
        .split(',')
        .map(|mark| mark.trim().strip_prefix('e')?.parse().ok())
        .collect()
}

/// Text HyperMe did not write, such as an event's title or a model's words, as it shows: hidden
/// characters dropped, on one line and never too long.
fn one_line(text: &str) -> String {
    // Each word cleaned by itself, so one of hidden characters alone leaves no gap.
    let words: Vec<String> = text.split_whitespace().map(sync::shown).collect();
    let line = words.join(" ");
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(TITLE_LIMIT) {
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
        None => line,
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
        let period = PERIODS.iter().find(|p| arguments["period"] == p.0);
        // `None` ends now.
        let (from, last) = match period {
            Some(_) if given("from") || given("to") => {
                return Err("give a period, or from and to, not both");
            }
            Some((_, before, after)) => {
                let days = time::Duration::days;
                let last = after.map(|after| now.date() + days(after));
                (now.date() - days(*before), last)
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
        tokio::time::timeout(ACCOUNT_LIMIT, search)
            .await
            .unwrap_or_else(|_| Err(TOOK_TOO_LONG.into()))
    }

    /// When an event is, in the user's time zone, as the model gets it.
    fn when(&self, found: &FoundEvent) -> String {
        let local = |at: UtcDateTime| at.to_offset(self.zone.offset_at(at));
        let (start, end) = (local(found.event.start), local(found.event.end));
        let day = |at: OffsetDateTime| {
            let weekday = at.weekday().to_string();
            format!("{} {}", &weekday[..3], at.date())
        };
        if found.event.all_day {
            // The end of an all-day event is the midnight after its last day.
            let last = end - time::Duration::SECOND;
            return if last.date() > start.date() {
                format!("{} to {}, all day", day(start), day(last))
            } else {
                format!("{}, all day", day(start))
            };
        }
        let clock = |at: OffsetDateTime| format!("{:02}:{:02}", at.hour(), at.minute());
        let until = if end.date() == start.date() {
            clock(end)
        } else {
            format!("{} {}", day(end), clock(end))
        };
        format!("{} {} to {until}", day(start), clock(start))
    }

    /// When an event is, and when it starts, in the user's time zone, as he reads them.
    fn shown_when(&self, found: &FoundEvent) -> (String, String) {
        let local = |at: UtcDateTime| {
            let at = at.to_offset(self.zone.offset_at(at));
            PrimitiveDateTime::new(at.date(), at.time())
        };
        let (start, end) = (local(found.event.start), local(found.event.end));
        let (all_day, year) = (found.event.all_day, local(self.now).year());
        (
            past_or_coming_text(start, end, all_day, year),
            start_text(start, all_day, year),
        )
    }

    /// The list for the model, each event with its mark, and whether it is all of them.
    fn list(&self, events: &[FoundEvent]) -> (Vec<Piece>, bool) {
        let mut found = self.seen.found();
        let (mut list, mut length) = (Vec::new(), 0);
        for event in events {
            let (when, starts) = self.shown_when(event);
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
            let known = found
                .items
                .iter()
                .position(|i| (&i.source, &i.id) == (&item.source, &item.id));
            let mark = known.unwrap_or(found.items.len()) + 1;
            // Only our marks have square brackets, so a title can never hold one.
            let title = item.title.replace('[', "(").replace(']', ")");
            let line = format!("[e{mark}] {}: {title}\n", self.when(event));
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
            if known.is_none() {
                found.items.push(item);
            }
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
