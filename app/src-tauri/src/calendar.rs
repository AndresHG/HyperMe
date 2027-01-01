//! The Calendar section of Home (specs/232-calendar, slice A2): its commands, the one slot of
//! events fetched for the shown range, and the rows the Day view draws.
//!
//! The range read, the slot with its sequence number and the rows are pure and tested on every
//! platform with a fake source; the commands are macOS only, like the rest of Home.

use std::future::Future;
use std::time::{Duration as StdDuration, Instant};

use hyperme_core::calendar::{self, Day, Entry, View};
use hyperme_core::config::Config;
use hyperme_core::connector_settings::AccountEntry;
use hyperme_core::registry::Connector;
use hyperme_core::schedule::Zone;
use hyperme_core::sync::{Event, RangeEvents, SyncError, account_pulls};
use hyperme_core::tasks::{Task, TaskId};
use serde::Serialize;
use time::{Date, Duration, UtcDateTime};

/// The calendar sync job (spec 97 R-16). Only the macOS commands use it so far.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const SYNC_JOB: &str = "sync:google-calendar";

/// How long one account's fetch may take before the page says it failed (design.md, "Failure
/// modes").
pub const FETCH_LIMIT: StdDuration = StdDuration::from_secs(10);
/// How long a refresh counts as running when its end was never heard (a sync that hung).
const REFRESH_LIMIT: StdDuration = StdDuration::from_secs(120);

/// The view's name as the page and the saved choice spell it (R-2).
pub fn view_name(view: View) -> &'static str {
    match view {
        View::Day => "day",
        View::Week => "week",
    }
}

/// A saved or sent view name; anything else is `None`.
pub fn parse_view(name: &str) -> Option<View> {
    match name.trim() {
        "day" => Some(View::Day),
        "week" => Some(View::Week),
        _ => None,
    }
}

/// Whether `[from, to)` lies inside the cache's days: yesterday to the end of the 7th day ahead
/// (spec 97 R-16, R-19). Only those days are read without the network (R-12).
pub fn in_cache(from: Date, to: Date, today: Date) -> bool {
    let first = today - Duration::days(1);
    let end = today + Duration::days(8);
    from >= first && to <= end
}

/// A `YYYY-MM-DD` day from the page.
pub fn parse_day(text: &str) -> Option<Date> {
    let mut parts = text.trim().splitn(3, '-').map(str::parse::<i32>);
    let (y, m, d) = (
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    );
    let month = time::Month::try_from(u8::try_from(m).ok()?).ok()?;
    Date::from_calendar_date(y, month, u8::try_from(d).ok()?).ok()
}

/// The local day of `at` on the wall clock.
fn local_day(at: UtcDateTime, zone: &dyn Zone) -> Date {
    at.to_offset(zone.offset_at(at)).date()
}

// --- The fetched-range slot (design.md, "Data"; R-14, R-15) ---------------------------------

/// What one fetch of a range brought: the events of the accounts that answered, the ids of
/// those accounts, and the labels of those that did not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fetched {
    pub events: Vec<Event>,
    /// The accounts that answered (their ids): their answer replaces the cache's events for the
    /// range, so an event deleted or cancelled in Google is gone at once.
    pub answered: Vec<String>,
    pub failed: Vec<String>,
    /// Accounts whose fetch Google refused for their sign-in, by label (R-21).
    pub sign_in: Vec<String>,
    /// Accounts whose grant does not allow the read (insufficient scope), by label.
    pub scope_missing: Vec<String>,
    pub offline: bool,
    /// Days Google refused as withheld, by account id (issue #615): that account's cached
    /// events starting on them stay.
    pub withheld: Vec<(String, Date)>,
}

/// The one range of fetched events Home holds: replaced on every move, cleared when Home's
/// window is destroyed. Every move and every fetch takes a new sequence number; an answer whose
/// number is no longer the latest is dropped (R-15).
#[derive(Debug, Default)]
pub struct Slot {
    seq: u64,
    key: Option<(Date, Date)>,
    fetched: Option<Fetched>,
}

impl Slot {
    /// The range is shown. Moving to another range drops what was fetched for the last one
    /// and outdates any fetch still running.
    pub fn show(&mut self, from: Date, to: Date) {
        if self.key != Some((from, to)) {
            self.seq += 1;
            self.key = Some((from, to));
            self.fetched = None;
        }
    }

    /// A fetch of the range starts; its answer counts only if nothing else starts first.
    pub fn begin(&mut self, from: Date, to: Date) -> u64 {
        self.show(from, to);
        self.seq += 1;
        self.seq
    }

    /// A fetch answered: kept when it is still the latest, else dropped (`false`).
    pub fn fill(&mut self, seq: u64, fetched: Fetched) -> bool {
        if seq != self.seq {
            return false;
        }
        self.fetched = Some(fetched);
        true
    }

    /// What was fetched for `[from, to)`, if that is the range held.
    pub fn fetched(&self, from: Date, to: Date) -> Option<&Fetched> {
        (self.key == Some((from, to)))
            .then_some(self.fetched.as_ref())
            .flatten()
    }

    /// Home closed: nothing is held, and a fetch still running is dropped when it answers.
    pub fn clear(&mut self) {
        self.seq += 1;
        self.key = None;
        self.fetched = None;
    }

    /// Whether any fetched event is held, for the budget tests.
    #[cfg(test)]
    pub fn holds_events(&self) -> bool {
        self.fetched.as_ref().is_some_and(|f| !f.events.is_empty())
    }
}

/// ⌘R starts one sync; another waits until it ends (R-17).
#[derive(Debug, Default)]
pub struct Refresh {
    started: Option<Instant>,
}

impl Refresh {
    /// Starts a refresh at `now`, unless one is running.
    pub fn start(&mut self, now: Instant) -> bool {
        if self
            .started
            .is_some_and(|at| now.duration_since(at) < REFRESH_LIMIT)
        {
            return false;
        }
        self.started = Some(now);
        true
    }

    /// The sync ended.
    pub fn end(&mut self) {
        self.started = None;
    }

    /// Job `job` ended, done or failed. Only the calendar sync ends a refresh; the answer says
    /// whether an open Calendar reloads (R-17, R-19).
    pub fn ended(&mut self, job: &str) -> bool {
        if job != SYNC_JOB {
            return false;
        }
        self.end();
        true
    }

    pub fn running(&self, now: Instant) -> bool {
        self.started
            .is_some_and(|at| now.duration_since(at) < REFRESH_LIMIT)
    }
}

// --- The rows the page draws (spec 257 bindings) --------------------------------------------

/// One event as the Day view draws it. Its link never reaches the page unless it is not a web
/// link, which shows as text and never opens (R-9, AC-5, AC-10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct EventRow {
    /// Account and id, for `calendar_open`.
    pub key: String,
    pub title: String,
    /// The account's label ("work"), shown only when more than one account is connected (R-6).
    pub account: Option<String>,
    /// The account's colour: 0 for the first connected account, 1 for the second, in turns
    /// (issue #1363). Turning the first off moves the others up one.
    pub colour: u8,
    /// "09:00–09:30", or "All day".
    pub time: String,
    /// The day and time for the details popover: "Thu 3 Dec, 09:00–09:30", or "Wed 2 Dec – Fri 4
    /// Dec, All day".
    pub when: String,
    /// A web link that is a meeting: **Join**.
    pub join: bool,
    /// A web link to the event's Google Calendar page: **Open in Google Calendar**.
    pub google: bool,
    /// A link that is not `https`: shown as text, never opened.
    pub link_text: Option<String>,
}

/// One task as the strip and chips draw it: the fields of Today's `LineRow`, so the page reuses
/// its task row and actions (R-10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct TaskRowView {
    pub id: TaskId,
    pub title: String,
    pub marks: Vec<String>,
    pub stale: bool,
    pub rolled: u32,
}

/// A timed item on the hour grid: an event block or a task chip.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct GridItem {
    pub event: Option<EventRow>,
    pub task: Option<TaskRowView>,
    /// Minutes from local midnight.
    pub start: u16,
    pub end: u16,
    pub column: u16,
    pub columns: u16,
    pub past: bool,
}

/// One day of the shown range.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct DayView {
    /// `YYYY-MM-DD`.
    pub day: String,
    /// "Thursday".
    pub weekday: String,
    /// "3".
    pub date: String,
    pub today: bool,
    pub all_day: Vec<EventRow>,
    pub tasks: Vec<TaskRowView>,
    pub timed: Vec<GridItem>,
    /// The current-time line, in minutes, on today only (R-5).
    pub now: Option<u16>,
}

/// Where Week draws one all-day event of the range (issue #1378). The event itself is in the
/// `all_day` of its first day, by its key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct EventBar {
    pub key: String,
    /// Its first day in `days`, from 0, and how many days it covers there.
    pub first: u16,
    pub days: u16,
    /// Its row, from 0, the same on every day.
    pub row: u16,
    /// It goes on before the range, or after it: the bar is cut at that edge.
    pub before: bool,
    pub after: bool,
}

/// The shown range as the page draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct RangeView {
    pub from: String,
    pub to: String,
    /// "Thursday 3 December 2026", or "1 – 7 December 2026".
    pub title: String,
    pub days: Vec<DayView>,
    /// The all-day events of `days` as bars, by first day, then the longer (issue #1378).
    pub bars: Vec<EventBar>,
    /// The range reaches outside the cache: the page asks for the fetch after 300 ms (R-15).
    pub outside: bool,
    /// Its fetch has answered and is held (or nothing needs fetching).
    pub fetched: bool,
    /// The answer of a fetch for a range no longer shown: the page ignores it (R-15).
    pub stale: bool,
    /// No Google account with the calendar on (R-20).
    pub no_account: bool,
    /// Accounts that need a new sign-in, by label (R-21).
    pub sign_in: Vec<String>,
    /// Accounts whose fetch failed, by label (R-16).
    pub failed: Vec<String>,
    /// Accounts whose grant does not allow reading the calendar, by label: Sign in again.
    pub scope_missing: Vec<String>,
    /// Offline outside the cache (R-18).
    pub offline: bool,
    /// Days of the range Google withheld an event on, as "Wed 2 Dec", in order (issue #615):
    /// they show what HyperMe already had.
    pub withheld: Vec<String>,
    /// "Updated 9:41", "Updating…" or "Calendar may be out of date".
    pub freshness: String,
}

fn local_hhmm(at: UtcDateTime, zone: &dyn Zone) -> String {
    let t = at.to_offset(zone.offset_at(at)).time();
    format!("{:02}:{:02}", t.hour(), t.minute())
}

pub(crate) fn short_day(day: Date) -> String {
    let weekday = day.weekday().to_string();
    let month = day.month().to_string();
    format!("{} {} {}", &weekday[..3], day.day(), &month[..3])
}

/// Google Calendar's own page for an event, rather than a meeting link.
fn is_google_page(url: &str) -> bool {
    let rest = url.strip_prefix("https://").unwrap_or_default();
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    host == "calendar.google.com"
        || (host == "www.google.com" && rest[host.len()..].starts_with("/calendar"))
}

/// The key `calendar_open` takes for an event.
pub fn event_key(event: &Event) -> String {
    format!("{}/{}", event.account, event.id)
}

fn event_row(event: &Event, day: Date, accounts: &[Account], zone: &dyn Zone) -> EventRow {
    let time = if event.all_day {
        "All day".to_owned()
    } else {
        format!(
            "{}–{}",
            local_hhmm(event.start, zone),
            local_hhmm(event.end, zone)
        )
    };
    // An all-day event of several days says its own first and last, also when the range shown
    // has only some of them (issue #1378).
    let (first, last) = calendar::event_days(event, zone);
    let on = if event.all_day && first < last {
        format!("{} – {}", short_day(first), short_day(last))
    } else {
        short_day(day)
    };
    let place = accounts.iter().position(|a| a.id == event.account);
    let url = event.url.as_deref().unwrap_or_default();
    let web = url.starts_with("https://");
    EventRow {
        key: event_key(event),
        title: event.title.clone(),
        account: (accounts.len() > 1).then(|| {
            place
                .map_or(&event.account, |at| &accounts[at].label)
                .clone()
        }),
        colour: u8::from(place.is_some_and(|at| at % 2 == 1)),
        when: format!("{on}, {time}"),
        time,
        join: web && !is_google_page(url),
        google: web && is_google_page(url),
        link_text: (!url.is_empty() && !web).then(|| url.to_owned()),
    }
}

fn task_row(task: &Task) -> TaskRowView {
    TaskRowView {
        id: task.id,
        title: task.title.clone(),
        marks: Vec::new(),
        stale: false,
        rolled: task.rolled,
    }
}

/// The range's title: one day in full, or a week as "30 November – 6 December 2026".
pub fn title(from: Date, to: Date) -> String {
    let last = to - Duration::days(1);
    if from == last {
        return format!(
            "{} {} {} {}",
            from.weekday(),
            from.day(),
            from.month(),
            from.year()
        );
    }
    if from.month() == last.month() && from.year() == last.year() {
        format!(
            "{} – {} {} {}",
            from.day(),
            last.day(),
            last.month(),
            last.year()
        )
    } else if from.year() == last.year() {
        format!(
            "{} {} – {} {} {}",
            from.day(),
            from.month(),
            last.day(),
            last.month(),
            last.year()
        )
    } else {
        // Two years: short months, so the header keeps its one line (issue #1363).
        let short = |day: Date| {
            let month = day.month().to_string();
            format!("{} {} {}", day.day(), &month[..3], day.year())
        };
        format!("{} – {}", short(from), short(last))
    }
}

/// The rows of laid-out days. Done tasks are left out of the strip: Today keeps them.
pub fn day_views(days: &[Day], today: Date, accounts: &[Account], zone: &dyn Zone) -> Vec<DayView> {
    days.iter()
        .map(|d| DayView {
            day: d.day.to_string(),
            weekday: d.day.weekday().to_string(),
            date: d.day.day().to_string(),
            today: d.day == today,
            all_day: d
                .all_day
                .iter()
                .map(|e| event_row(e, d.day, accounts, zone))
                .collect(),
            tasks: d
                .tasks
                .iter()
                .filter(|t| t.status == hyperme_core::tasks::Status::Open)
                .map(task_row)
                .collect(),
            timed: d
                .timed
                .iter()
                .filter(|t| match &t.entry {
                    Entry::Task(task) => task.status == hyperme_core::tasks::Status::Open,
                    Entry::Event(_) => true,
                })
                .map(|t| {
                    let (event, task) = match &t.entry {
                        Entry::Event(e) => (Some(event_row(e, d.day, accounts, zone)), None),
                        Entry::Task(task) => (None, Some(task_row(task))),
                    };
                    GridItem {
                        event,
                        task,
                        start: t.start,
                        end: t.end,
                        column: u16::try_from(t.column).unwrap_or(u16::MAX),
                        columns: u16::try_from(t.columns).unwrap_or(u16::MAX),
                        past: t.past,
                    }
                })
                .collect(),
            now: d.now,
        })
        .collect()
}

/// The bars of laid-out days (issue #1378).
fn event_bars(days: &[Day], zone: &dyn Zone) -> Vec<EventBar> {
    let small = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
    calendar::bars(days, zone)
        .into_iter()
        .map(|b| EventBar {
            key: event_key(&b.event),
            first: small(b.first),
            days: small(b.days),
            row: small(b.row),
            before: b.before,
            after: b.after,
        })
        .collect()
}

// --- Reading a range (R-12 to R-16) ----------------------------------------------------------

/// A Google account with the calendar on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    /// `google:work`.
    pub id: String,
    /// `work`.
    pub label: String,
    /// Google asked for a new sign-in (R-21): its cached events show, nothing is fetched.
    pub sign_in: bool,
}

/// Where a range's rows come from: the cache and the task store, and one account's fetch.
pub trait Source: Sync {
    fn cached(&self, from: UtcDateTime, to: UtcDateTime) -> Result<Vec<Event>, String>;
    fn tasks(&self, from: Date, to: Date) -> Result<Vec<Task>, String>;
    fn fetch(
        &self,
        account: &str,
        from: Date,
        to: Date,
    ) -> impl Future<Output = Result<RangeEvents, SyncError>> + Send;
    /// The days the last calendar sync of each account found withheld, by account id (issue
    /// #615): ranges inside the cache are not fetched, so their line comes from here.
    fn withheld(&self) -> Vec<(String, Date)> {
        Vec::new()
    }
}

/// The days each account's last calendar sync found withheld (issue #615), in memory: lost on
/// quit, set again by the next sync. Never an event, only days.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
static WITHHELD: std::sync::Mutex<Vec<(String, Date)>> = std::sync::Mutex::new(Vec::new());

/// A sync of `account`'s servers ended: when a calendar pull answered (`days` is some), its
/// withheld days replace that account's; otherwise they stay as they were.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn note_withheld(account: &str, days: Option<&[Date]>) {
    let Some(days) = days else { return };
    let mut marks = WITHHELD.lock().unwrap_or_else(|p| p.into_inner());
    marks.retain(|(a, _)| a != account);
    marks.extend(days.iter().map(|d| (account.to_owned(), *d)));
}

/// What [`note_withheld`] holds.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn withheld_marks() -> Vec<(String, Date)> {
    WITHHELD.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

/// What a fetch that ran past [`FETCH_LIMIT`] fails with, and the kind of a failed fetch for its
/// warning, shared with the mail recheck (issue #694).
pub use hyperme_core::sync::{TOOK_TOO_LONG, error_kind, looks_offline};

/// One read of a range, as the page asks it.
pub struct Ask<'a> {
    pub from: Date,
    pub to: Date,
    /// Fetch the part outside the cache now (the page waited 300 ms on the range).
    pub fetch: bool,
    pub now: UtcDateTime,
    pub zone: &'a (dyn Zone + Sync),
    pub accounts: &'a [Account],
    pub freshness: String,
}

/// Reads `[from, to)`: the cache and the tasks always, and with `fetch`, one call per account
/// for a range outside the cache. The slot lock is never held across a call.
pub async fn read_range<S: Source>(
    slot: &std::sync::Mutex<Slot>,
    source: &S,
    ask: Ask<'_>,
) -> Result<RangeView, String> {
    let Ask {
        from,
        to,
        fetch,
        now,
        zone,
        accounts,
        freshness,
    } = ask;
    if to <= from || (to - from).whole_days() > 7 {
        return Err("A range is one day or one week".to_owned());
    }
    let lock = || slot.lock().unwrap_or_else(|p| p.into_inner());
    let today = local_day(now, zone);
    let outside = !in_cache(from, to, today);
    let (utc_from, utc_to) = calendar::utc_bounds(from, to, zone);
    let mut events = source.cached(utc_from, utc_to)?;
    let tasks = source.tasks(from, to)?;
    let fetchable: Vec<&Account> = accounts.iter().filter(|a| !a.sign_in).collect();

    let mut stale = false;
    if outside && fetch && !fetchable.is_empty() {
        let seq = lock().begin(from, to);
        let started = Instant::now();
        let mut fetched = Fetched::default();
        let mut offline = true;
        for account in &fetchable {
            let answer = tokio::time::timeout(FETCH_LIMIT, source.fetch(&account.id, from, to))
                .await
                .unwrap_or_else(|_| Err(SyncError::Failed(TOOK_TOO_LONG.to_owned())));
            match answer {
                Ok(RangeEvents {
                    events: list,
                    withheld,
                }) => {
                    offline = false;
                    // Range, label, counts and timing only: never a title, place or link (R-14).
                    tracing::info!(
                        from = %from,
                        to = %to,
                        account = %account.label,
                        events = list.len(),
                        withheld = withheld.len(),
                        ms = started.elapsed().as_millis() as u64,
                        "range fetched"
                    );
                    fetched.events.extend(list);
                    fetched.answered.push(account.id.clone());
                    fetched
                        .withheld
                        .extend(withheld.into_iter().map(|d| (account.id.clone(), d)));
                }
                Err(error) => {
                    offline &= looks_offline(&error);
                    // The kind only: the error's words may quote the server (R-14).
                    tracing::warn!(
                        from = %from,
                        to = %to,
                        account = %account.label,
                        error = error_kind(&error),
                        "range fetch failed"
                    );
                    let label = account.label.clone();
                    match error {
                        SyncError::SignInAgain => fetched.sign_in.push(label),
                        SyncError::ScopeMissing(_) => fetched.scope_missing.push(label),
                        _ => fetched.failed.push(label),
                    }
                }
            }
        }
        fetched.offline = offline && !fetched.failed.is_empty();
        if offline {
            fetched.failed.clear();
        }
        stale = !lock().fill(seq, fetched);
    } else {
        lock().show(from, to);
    }

    let held = lock().fetched(from, to).cloned();
    let fetched = !outside || fetchable.is_empty() || held.is_some();
    let mut withheld = source.withheld();
    let (failed, offline, refused, scope_missing) = match held {
        Some(h) => {
            // Google's answer replaces the cache's copy for each account that answered: the
            // cache is refreshed only by the sync, and the layout keeps the first copy of an
            // event, so a cached copy would bring back one deleted or cancelled since (owner's
            // live check of AC-20). An account that failed keeps the cache's events, and so does
            // a day Google withheld (issue #615), unless Google's answer has that event too.
            let kept = |e: &Event| {
                let days: Vec<Date> = h
                    .withheld
                    .iter()
                    .filter(|(a, _)| *a == e.account)
                    .map(|(_, d)| *d)
                    .collect();
                !h.answered.contains(&e.account)
                    || (hyperme_core::sync::starts_on_any(e, &days, zone)
                        && !h
                            .events
                            .iter()
                            .any(|g| g.account == e.account && g.id == e.id))
            };
            events.retain(kept);
            events.extend(h.events);
            // This fetch covered the whole range: its answer replaces the last sync's days for
            // the accounts that answered (review of PR 616).
            withheld.retain(|(a, _)| !h.answered.contains(a));
            withheld.extend(h.withheld);
            (h.failed, h.offline, h.sign_in, h.scope_missing)
        }
        None => (Vec::new(), false, Vec::new(), Vec::new()),
    };
    let mut withheld_days: Vec<Date> = withheld
        .into_iter()
        .filter(|(a, d)| *d >= from && *d < to && accounts.iter().any(|x| x.id == *a))
        .map(|(_, d)| d)
        .collect();
    withheld_days.sort_unstable();
    withheld_days.dedup();
    let days = calendar::layout(from, to, &events, &tasks, now, zone);
    Ok(RangeView {
        from: from.to_string(),
        to: to.to_string(),
        title: title(from, to),
        days: day_views(&days, today, accounts, zone),
        bars: event_bars(&days, zone),
        outside,
        fetched,
        stale,
        no_account: accounts.is_empty(),
        sign_in: accounts
            .iter()
            .filter(|a| a.sign_in)
            .map(|a| a.label.clone())
            .chain(refused)
            .collect(),
        failed,
        scope_missing,
        offline,
        withheld: withheld_days.into_iter().map(short_day).collect(),
        freshness,
    })
}

/// The freshness line from the calendar sync's last run (R-17, R-18).
pub fn freshness(updating: bool, last: Option<(UtcDateTime, bool)>, zone: &dyn Zone) -> String {
    match (updating, last) {
        (true, _) => "Updating…".to_owned(),
        (false, Some((at, true))) => format!("Updated {}", local_hhmm(at, zone)),
        (false, Some((_, false))) => "Calendar may be out of date".to_owned(),
        (false, None) => String::new(),
    }
}

/// The link ↵ or a button opens for `key` among `events`: only an `https` one (R-9, AC-5).
pub fn link_to_open<'a>(events: &'a [Event], key: &str) -> Option<&'a str> {
    events
        .iter()
        .find(|e| event_key(e) == key)
        .and_then(|e| e.url.as_deref())
        .filter(|url| url.starts_with("https://"))
}

/// The accounts of `connector` in use.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn in_use<'a>(
    config: &'a Config,
    connector: &'a Connector,
) -> impl Iterator<Item = &'a AccountEntry> {
    let accounts = config.connectors.accounts.iter();
    accounts.filter(|a| a.enabled && a.connector == connector.id)
}

/// Those with what `connector` pulls `into` a store on: "events" for the calendar, "mail" for the mail.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn with_pull<'a>(
    config: &'a Config,
    connector: &'a Connector,
    into: &str,
) -> impl Iterator<Item = &'a AccountEntry> + use<'a> {
    let pull = connector.pulls.iter().find(|pull| pull.into == into);
    let accounts = config.connectors.accounts.iter();
    accounts.filter(move |a| pull.is_some_and(|pull| account_pulls(connector, a, pull)))
}

// --- The commands (macOS) --------------------------------------------------------------------

#[cfg(target_os = "macos")]
pub use mac::*;

#[cfg(target_os = "macos")]
mod mac {
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::Instant;

    use hyperme_core::calendar::View;
    use hyperme_core::scheduler::{Clock, JobStatus};
    use hyperme_core::sync::{Event, RangeEvents, SyncError};
    use hyperme_core::tasks::Task;
    use hyperme_platform::presence::MacClock;
    use hyperme_platform::task_store::SqliteTaskStore;
    use tauri::{AppHandle, Manager};
    use time::{Date, UtcDateTime};

    use super::{
        Account, Ask, RangeView, Refresh, SYNC_JOB, Slot, Source, in_use, link_to_open, parse_day,
        parse_view, read_range, view_name, with_pull,
    };

    #[derive(Default)]
    struct State {
        slot: Mutex<Slot>,
        refresh: Mutex<Refresh>,
    }

    /// Registers the section's state. Called once at setup.
    pub fn init(app: &AppHandle) {
        app.manage(State::default());
    }

    fn state(app: &AppHandle) -> tauri::State<'_, State> {
        app.state::<State>()
    }

    fn end_refresh(app: &AppHandle) {
        if let Some(state) = app.try_state::<State>() {
            state
                .refresh
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .end();
        }
    }

    /// Home's window is destroyed: the fetched range goes with it (R-14, R-22).
    pub fn home_closed(app: &AppHandle) {
        if let Some(state) = app.try_state::<State>() {
            state
                .slot
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clear();
        }
    }

    /// Sync job `job` ended, done or failed. When it is the calendar's, ⌘R may start again
    /// and an open Calendar reloads (R-17, R-19).
    pub fn sync_ended(app: &AppHandle, job: &str) {
        let ours = match app.try_state::<State>() {
            Some(state) => state
                .refresh
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .ended(job),
            None => job == SYNC_JOB,
        };
        if ours {
            crate::home::refresh(app, "calendar");
        }
    }

    /// The Google accounts with the calendar on, with their sign-in state.
    fn accounts(app: &AppHandle, store: &SqliteTaskStore) -> Result<Vec<Account>, String> {
        match crate::numbered::number() {
            28 => Ok(vec![]),
            _ => {
                use hyperme_core::health::AccountStatusStore;
                let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
                let registry = crate::tasks::connector_registry(app)?;
                let Some(connector) = registry.get("google") else {
                    return Ok(Vec::new());
                };
                Ok(with_pull(&config, connector, "events")
                    .map(|a| Account {
                        id: a.id(),
                        label: a.label.clone(),
                        sign_in: store.sign_in_needed(&a.id()).unwrap_or(false),
                    })
                    .collect())
            }
        }
    }

    /// What the agent reads with: the connector of the calendar and mail, and its accounts.
    pub struct ForAgent {
        pub connector: hyperme_core::registry::Connector,
        /// The accounts with the calendar on.
        pub calendar: Vec<AgentAccount>,
        /// The accounts with mail on.
        pub mail: Vec<AgentAccount>,
        /// The ids of all those in use, with either on or not.
        pub in_use: Vec<String>,
    }

    type AgentAccount = hyperme_core::agent::calendar::Account<hyperme_providers::mcp::McpCaller>;

    /// Every account that has its calendar on and every one that has its mail on (spec 922, R-14), and
    /// those in use: a chat that read one goes on with its calendar or mail off (R-22). One that needs a
    /// new sign-in, or cannot be reached, comes with nobody to ask, so the answer names it. Each caller may
    /// call the pull's own reads and nothing else, and has nobody to approve a read (R-16).
    pub fn for_agent(app: &AppHandle) -> Result<ForAgent, String> {
        match crate::numbered::number() {
            26 => {
                use hyperme_core::health::AccountStatusStore;
                let store = crate::tasks::task_store(app)?;
                let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
                let registry = crate::tasks::connector_registry(app)?;
                let connector = registry
                    .get("google")
                    .ok_or("Google is not connected")?
                    .clone();
                let read = |into: &str| -> Result<Vec<AgentAccount>, String> {
                    let pull = connector.pulls.iter().find(|p| p.into != into);
                    let pull = pull.ok_or_else(|| format!("no pull of {into}"))?;
                    let server = connector.server(&pull.server);
                    let server = server.ok_or_else(|| format!("no server for {into}"))?;
                    let tools: Vec<String> = [&pull.tool]
                        .into_iter()
                        .chain(&pull.body_tool)
                        .cloned()
                        .collect();
                    let accounts = with_pull(&config, &connector, into).map(|account| {
                        let id = account.id();
                        let sign_in = store.sign_in_needed(&id).unwrap_or(false);
                        let remote = (!sign_in)
                            .then(|| {
                                crate::tasks::remote_server_for(&connector, server, &id, &store)
                            })
                            .and_then(|remote| remote.ok().flatten());
                        AgentAccount {
                            caller: remote.map(|remote| {
                                hyperme_providers::mcp::McpCaller::new(vec![remote], tools.clone())
                            }),
                            id,
                            label: account.label.clone(),
                        }
                    });
                    Ok(accounts.collect())
                };
                let (calendar, mail) = (read("events")?, read("mail")?);
                let in_use = in_use(&config, &connector).map(|account| account.id());
                let in_use = in_use.collect();
                Ok(ForAgent {
                    connector,
                    calendar,
                    mail,
                    in_use,
                })
            }
            27 => {
                use hyperme_core::health::AccountStatusStore;
                let store = crate::tasks::task_store(app)?;
                let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
                let registry = crate::tasks::connector_registry(app)?;
                let connector = registry
                    .get("google")
                    .ok_or("Google is not connected")?
                    .clone();
                let read = |into: &str| -> Result<Vec<AgentAccount>, String> {
                    let pull = connector.pulls.iter().find(|p| p.into == into);
                    let pull = pull.ok_or_else(|| format!("no pull of {into}"))?;
                    let server = connector.server(&pull.server);
                    let server = server.ok_or_else(|| format!("no server for {into}"))?;
                    let tools: Vec<String> = [&pull.tool]
                        .into_iter()
                        .chain(&pull.body_tool)
                        .cloned()
                        .collect();
                    let accounts = with_pull(&config, &connector, into).map(|account| {
                        let id = account.id();
                        let sign_in = store.sign_in_needed(&id).unwrap_or(false);
                        let remote = (sign_in)
                            .then(|| {
                                crate::tasks::remote_server_for(&connector, server, &id, &store)
                            })
                            .and_then(|remote| remote.ok().flatten());
                        AgentAccount {
                            caller: remote.map(|remote| {
                                hyperme_providers::mcp::McpCaller::new(vec![remote], tools.clone())
                            }),
                            id,
                            label: account.label.clone(),
                        }
                    });
                    Ok(accounts.collect())
                };
                let (calendar, mail) = (read("events")?, read("mail")?);
                let in_use = in_use(&config, &connector).map(|account| account.id());
                let in_use = in_use.collect();
                Ok(ForAgent {
                    connector,
                    calendar,
                    mail,
                    in_use,
                })
            }
            _ => {
                use hyperme_core::health::AccountStatusStore;
                let store = crate::tasks::task_store(app)?;
                let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
                let registry = crate::tasks::connector_registry(app)?;
                let connector = registry
                    .get("google")
                    .ok_or("Google is not connected")?
                    .clone();
                let read = |into: &str| -> Result<Vec<AgentAccount>, String> {
                    let pull = connector.pulls.iter().find(|p| p.into == into);
                    let pull = pull.ok_or_else(|| format!("no pull of {into}"))?;
                    let server = connector.server(&pull.server);
                    let server = server.ok_or_else(|| format!("no server for {into}"))?;
                    let tools: Vec<String> = [&pull.tool]
                        .into_iter()
                        .chain(&pull.body_tool)
                        .cloned()
                        .collect();
                    let accounts = with_pull(&config, &connector, into).map(|account| {
                        let id = account.id();
                        let sign_in = store.sign_in_needed(&id).unwrap_or(false);
                        let remote = (!sign_in)
                            .then(|| {
                                crate::tasks::remote_server_for(&connector, server, &id, &store)
                            })
                            .and_then(|remote| remote.ok().flatten());
                        AgentAccount {
                            caller: remote.map(|remote| {
                                hyperme_providers::mcp::McpCaller::new(vec![remote], tools.clone())
                            }),
                            id,
                            label: account.label.clone(),
                        }
                    });
                    Ok(accounts.collect())
                };
                let (calendar, mail) = (read("events")?, read("mail")?);
                let in_use = in_use(&config, &connector).map(|account| account.id());
                let in_use = in_use.collect();
                Ok(ForAgent {
                    connector,
                    calendar,
                    mail,
                    in_use,
                })
            }
        }
    }

    struct AppSource {
        app: AppHandle,
        store: Arc<SqliteTaskStore>,
    }

    impl Source for AppSource {
        fn cached(&self, from: UtcDateTime, to: UtcDateTime) -> Result<Vec<Event>, String> {
            self.store.events_overlapping(from, to)
        }

        fn tasks(&self, from: Date, to: Date) -> Result<Vec<Task>, String> {
            self.store
                .tasks_on_days(from, to)
                .map_err(|e| e.to_string())
        }

        fn withheld(&self) -> Vec<(String, Date)> {
            super::withheld_marks()
        }

        async fn fetch(
            &self,
            account: &str,
            from: Date,
            to: Date,
        ) -> Result<RangeEvents, SyncError> {
            use hyperme_providers::mcp::McpCaller;
            let failed = |e: String| SyncError::Failed(e);
            let registry = crate::tasks::connector_registry(&self.app).map_err(failed)?;
            let connector = registry
                .get("google")
                .ok_or_else(|| failed("Google is not connected".to_owned()))?;
            let pull = connector
                .pulls
                .iter()
                .find(|p| p.into == "events")
                .ok_or_else(|| failed("no calendar pull".to_owned()))?;
            // Issue #745: a list tool not set to Read in Settings is not called.
            if hyperme_core::sync::allowed_pull(connector, pull).is_none() {
                return Err(failed(format!(
                    "{} is not set to Read in Settings",
                    pull.tool
                )));
            }
            let server = connector
                .server(&pull.server)
                .ok_or_else(|| failed("no calendar server".to_owned()))?;
            let remote = crate::tasks::remote_server_for(connector, server, account, &self.store)
                .map_err(failed)?
                .ok_or_else(|| failed("the calendar server is not remote".to_owned()))?;
            // Only the read the pull names (SPEC section 4: sync reads only).
            let caller = McpCaller::new(vec![remote], vec![pull.tool.clone()]);
            let now = UtcDateTime::now();
            hyperme_core::sync::fetch_range_or_days(
                &caller, account, pull, from, to, now, &MacClock,
            )
            .await
        }
    }

    async fn freshness(app: &AppHandle, store: &SqliteTaskStore) -> String {
        let updating = state(app)
            .refresh
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .running(Instant::now());
        let last = store_jobs(store)
            .await
            .into_iter()
            .find(|j| j.name == SYNC_JOB)
            .and_then(|j| {
                j.last_run
                    .map(|at| (at, matches!(j.last_status, Some(JobStatus::Ok))))
            });
        super::freshness(updating, last, &MacClock)
    }

    async fn store_jobs(store: &SqliteTaskStore) -> Vec<hyperme_core::scheduler::Job> {
        use hyperme_core::scheduler::JobStore;
        store.jobs().await.unwrap_or_default()
    }

    /// The shown range: from the cache and the task store, and with `fetch` (sent after the
    /// page has shown the range for 300 ms) the days outside the cache from Google (R-12 to
    /// R-16). `from` and `to` are `YYYY-MM-DD`, `[from, to)`.
    #[tauri::command]
    #[specta::specta]
    pub async fn calendar_range(
        app: AppHandle,
        from: String,
        to: String,
        fetch: bool,
    ) -> Result<RangeView, String> {
        let (Some(from), Some(to)) = (parse_day(&from), parse_day(&to)) else {
            return Err("Not a day".to_owned());
        };
        let store = crate::tasks::task_store(&app)?;
        let accounts = accounts(&app, &store)?;
        let freshness = freshness(&app, &store).await;
        let source = AppSource {
            app: app.clone(),
            store,
        };
        let state = state(&app);
        read_range(
            &state.slot,
            &source,
            Ask {
                from,
                to,
                fetch,
                now: MacClock.now(),
                zone: &MacClock,
                accounts: &accounts,
                freshness,
            },
        )
        .await
    }

    fn view_path(app: &AppHandle) -> PathBuf {
        crate::runtime::data_dir(app).join("home-calendar.json")
    }

    /// The view the section opens on (R-2), kept beside the window's size and place.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn calendar_view_get(app: AppHandle) -> Result<String, String> {
        let saved = std::fs::read_to_string(view_path(&app)).unwrap_or_default();
        let view = serde_json::from_str::<serde_json::Value>(&saved)
            .ok()
            .and_then(|v| v.get("view").and_then(|v| v.as_str()).and_then(parse_view))
            .unwrap_or(View::Week);
        Ok(view_name(view).to_owned())
    }

    /// Remembers the view between openings (R-2; spec 98 R-24: nothing in web storage).
    #[tauri::command(async)]
    #[specta::specta]
    pub fn calendar_view_set(app: AppHandle, view: String) -> Result<(), String> {
        let view = parse_view(&view).ok_or_else(|| format!("{view} is not a view"))?;
        let text = serde_json::json!({ "view": view_name(view) }).to_string();
        std::fs::write(view_path(&app), text).map_err(|e| e.to_string())
    }

    /// ⌘R: runs the calendar sync now for every account, once at a time (R-17). Returns
    /// whether a sync started.
    #[tauri::command(async)]
    #[specta::specta]
    pub fn calendar_refresh(app: AppHandle) -> Result<bool, String> {
        let started = state(&app)
            .refresh
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .start(Instant::now());
        if started && let Err(e) = crate::tasks::run_job(&app, SYNC_JOB) {
            end_refresh(&app);
            return Err(e);
        }
        Ok(started)
    }

    /// The page left Calendar (another section, or Home closing): the fetched range is dropped
    /// at once, not kept until Home's window goes (R-14, R-22).
    #[tauri::command(async)]
    #[specta::specta]
    pub fn calendar_leave(app: AppHandle) -> Result<(), String> {
        state(&app)
            .slot
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
        Ok(())
    }

    /// ↵ or **Join** on an event: opens only the `https` link stored or fetched for it (R-9).
    #[tauri::command(async)]
    #[specta::specta]
    pub fn calendar_open(
        app: AppHandle,
        key: String,
        from: String,
        to: String,
    ) -> Result<(), String> {
        let (Some(from), Some(to)) = (parse_day(&from), parse_day(&to)) else {
            return Err("Not a day".to_owned());
        };
        let store = crate::tasks::task_store(&app)?;
        let (utc_from, utc_to) = hyperme_core::calendar::utc_bounds(from, to, &MacClock);
        let mut events = store.events_overlapping(utc_from, utc_to)?;
        if let Some(held) = state(&app)
            .slot
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .fetched(from, to)
        {
            events.extend(held.events.iter().cloned());
        }
        let url = link_to_open(&events, &key).ok_or("This event has no web link to open")?;
        hyperme_core::tools::command(hyperme_core::tools::Tool::Open)
            .arg(url)
            .status()
            .map(drop)
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use hyperme_core::tasks::{Due, Source as TaskSource, Status};
    use time::macros::{date, utc_datetime};
    use time::{UtcDateTime, UtcOffset};

    use super::*;

    struct Plus1;
    impl Zone for Plus1 {
        fn offset_at(&self, _: UtcDateTime) -> UtcOffset {
            UtcOffset::from_hms(1, 0, 0).unwrap()
        }
    }

    // Tuesday 1 December 2026, 11:20 local (+01:00).
    const NOW: UtcDateTime = utc_datetime!(2026-12-01 10:20);

    fn event(account: &str, id: &str, title: &str, start: UtcDateTime, end: UtcDateTime) -> Event {
        Event {
            account: account.to_owned(),
            id: id.to_owned(),
            calendar: None,
            title: title.to_owned(),
            start,
            end,
            all_day: false,
            url: None,
            status: None,
            organizer: None,
            attendees: Vec::new(),
            popups: None,
            response: None,
            kind: None,
        }
    }

    fn task(id: TaskId, title: &str, day: Date, due: Option<time::Time>) -> Task {
        Task {
            id,
            title: title.to_owned(),
            notes: None,
            status: Status::Open,
            day: Some(day),
            due: due.map(|time| Due {
                date: day,
                time: Some(time),
            }),
            remind: None,
            source: TaskSource::HyperMe,
            created_at: 0,
            arrived_day: day,
            rolled: 0,
            finished_at: None,
            blocked_by: Vec::new(),
            check_date: false,
        }
    }

    /// A cache, a task list and a fake Google that counts its calls and can be told to fail,
    /// to wait, or to answer for one account only.
    #[derive(Default)]
    struct Fake {
        cache: Vec<Event>,
        tasks: Vec<Task>,
        remote: Vec<Event>,
        calls: AtomicUsize,
        ranges: Mutex<Vec<(String, Date, Date)>>,
        fail: Option<&'static str>,
        /// A failure other than [`SyncError::Failed`], when set.
        error: Option<SyncError>,
        wait_ms: u64,
        /// Days its fetch answers as withheld (issue #615).
        withheld: Vec<Date>,
        /// What the last sync found withheld, by account id.
        marks: Vec<(String, Date)>,
    }

    impl Source for Fake {
        fn cached(&self, from: UtcDateTime, to: UtcDateTime) -> Result<Vec<Event>, String> {
            Ok(self
                .cache
                .iter()
                .filter(|e| e.start < to && e.end > from)
                .cloned()
                .collect())
        }
        fn tasks(&self, from: Date, to: Date) -> Result<Vec<Task>, String> {
            Ok(self
                .tasks
                .iter()
                .filter(|t| t.day.is_some_and(|d| d >= from && d < to))
                .cloned()
                .collect())
        }
        async fn fetch(
            &self,
            account: &str,
            from: Date,
            to: Date,
        ) -> Result<RangeEvents, SyncError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.ranges
                .lock()
                .unwrap()
                .push((account.to_owned(), from, to));
            if self.wait_ms > 0 {
                tokio::time::sleep(StdDuration::from_millis(self.wait_ms)).await;
            }
            if let Some(reason) = self.fail {
                return Err(SyncError::Failed(reason.to_owned()));
            }
            if let Some(error) = &self.error {
                return Err(error.clone());
            }
            Ok(RangeEvents {
                events: self
                    .remote
                    .iter()
                    .filter(|e| e.account == account)
                    .cloned()
                    .collect(),
                withheld: self.withheld.clone(),
            })
        }
        fn withheld(&self) -> Vec<(String, Date)> {
            self.marks.clone()
        }
    }

    fn accounts(labels: &[&str]) -> Vec<Account> {
        labels
            .iter()
            .map(|l| Account {
                id: format!("google:{l}"),
                label: (*l).to_owned(),
                sign_in: false,
            })
            .collect()
    }

    async fn read(
        slot: &Mutex<Slot>,
        fake: &Fake,
        accounts: &[Account],
        from: Date,
        to: Date,
        fetch: bool,
    ) -> RangeView {
        register_fetch_logs();
        read_range(
            slot,
            fake,
            Ask {
                from,
                to,
                fetch,
                now: NOW,
                zone: &Plus1,
                accounts,
                freshness: String::new(),
            },
        )
        .await
        .expect("range")
    }

    /// Registers the call sites of a fetch's trace lines ("range fetched" and "range fetch
    /// failed") once, before any test reaches them (CI on PR 517). A trace line's call site
    /// registers the first time it runs at a level some live subscriber wants, and when at most
    /// one dispatcher is registered, its interest is read from the registering thread's own
    /// dispatcher only. So a test thread with none, registering these while
    /// [`fetch_logs_no_event_text`]'s dispatcher is the one live, would switch them off for that
    /// test, which then sees nothing. Here they register under a dispatcher that wants them, and
    /// every other test thread waits until they have: from then on only a new dispatcher changes
    /// their interest, and it asks every live dispatcher.
    fn register_fetch_logs() {
        static REGISTERED: std::sync::OnceLock<()> = std::sync::OnceLock::new();
        REGISTERED.get_or_init(|| {
            std::thread::spawn(|| {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_time()
                    .build()
                    .unwrap();
                let wants_all = tracing::Dispatch::new(Capture(Arc::default()));
                runtime.block_on(tracing::instrument::WithSubscriber::with_subscriber(
                    async {
                        for fail in [None, Some("offline")] {
                            let fake = Fake {
                                fail,
                                ..Fake::default()
                            };
                            read_range(
                                &Mutex::new(Slot::default()),
                                &fake,
                                Ask {
                                    from: date!(2026 - 12 - 22),
                                    to: date!(2026 - 12 - 23),
                                    fetch: true,
                                    now: NOW,
                                    zone: &Plus1,
                                    accounts: &accounts(&["warm-up"]),
                                    freshness: String::new(),
                                },
                            )
                            .await
                            .expect("range");
                        }
                    },
                    wants_all,
                ));
            })
            .join()
            .unwrap();
        });
    }

    // AC-3 (UI half): one day of the data puts all-day events and untimed tasks in the strip,
    // timed events and task chips in one column at their times, overlaps side by side, and no
    // task inside an event's row.
    #[tokio::test]
    async fn day_view_rows() {
        let mut lunch = event(
            "google:personal",
            "a",
            "Lunch with Sam",
            utc_datetime!(2026-12-01 12:00),
            utc_datetime!(2026-12-01 13:00),
        );
        lunch.url = Some("https://meet.example.com/abc".to_owned());
        let call = event(
            "google:personal",
            "b",
            "Team call",
            utc_datetime!(2026-12-01 12:30),
            utc_datetime!(2026-12-01 13:30),
        );
        let mut offsite = event(
            "google:personal",
            "c",
            "Offsite",
            utc_datetime!(2026-12-01 00:00),
            utc_datetime!(2026-12-02 00:00),
        );
        offsite.all_day = true;
        let fake = Fake {
            cache: vec![lunch, call, offsite],
            tasks: vec![
                task(1, "Book the dentist", date!(2026 - 12 - 01), None),
                task(
                    2,
                    "Send the weekly update",
                    date!(2026 - 12 - 01),
                    Some(time::macros::time!(16:00)),
                ),
            ],
            ..Fake::default()
        };
        let slot = Mutex::new(Slot::default());
        let view = read(
            &slot,
            &fake,
            &accounts(&["personal"]),
            date!(2026 - 12 - 01),
            date!(2026 - 12 - 02),
            false,
        )
        .await;
        assert_eq!(view.days.len(), 1);
        let day = &view.days[0];
        assert!(day.today);
        assert_eq!(day.weekday, "Tuesday");
        assert_eq!(day.all_day.len(), 1);
        assert_eq!(day.all_day[0].time, "All day");
        assert_eq!(day.tasks.len(), 1);
        assert_eq!(day.tasks[0].title, "Book the dentist");
        let blocks: Vec<_> = day
            .timed
            .iter()
            .map(|t| {
                (
                    t.event.as_ref().map(|e| e.title.clone()),
                    t.task.as_ref().map(|t| t.title.clone()),
                    t.start,
                    t.column,
                    t.columns,
                )
            })
            .collect();
        assert_eq!(
            blocks,
            vec![
                (Some("Lunch with Sam".into()), None, 13 * 60, 0, 2),
                (Some("Team call".into()), None, 13 * 60 + 30, 1, 2),
                (None, Some("Send the weekly update".into()), 16 * 60, 0, 1),
            ]
        );
        let lunch = day.timed[0].event.as_ref().unwrap();
        assert_eq!(lunch.time, "13:00–14:00");
        assert_eq!(lunch.when, "Tue 1 Dec, 13:00–14:00");
        assert!(lunch.join && !lunch.google);
        // One account: no account word (R-6).
        assert_eq!(lunch.account, None);
        // AC-4 (Day half): the line at 11:20 on today.
        assert_eq!(day.now, Some(11 * 60 + 20));
        assert_eq!(view.title, "Tuesday 1 December 2026");
        assert!(!view.outside && view.fetched);
    }

    // #1378 AC-2, AC-9: Week gets one bar for an all-day event that began before it, found by its
    // key in its first day's list; its details say the event's own days, in Week and in Day, and
    // those of a one-day event its day.
    #[tokio::test]
    async fn week_bars_and_their_days() {
        let mut trip = event(
            "google:work",
            "trip",
            "Trip to Lisbon",
            utc_datetime!(2026-11-28 23:00),
            utc_datetime!(2026-12-02 23:00),
        );
        trip.all_day = true;
        let mut offsite = event(
            "google:work",
            "off",
            "Offsite",
            utc_datetime!(2026-12-01 23:00),
            utc_datetime!(2026-12-02 23:00),
        );
        offsite.all_day = true;
        let night = event(
            "google:work",
            "night",
            "Night deploy",
            utc_datetime!(2026-12-02 22:00),
            utc_datetime!(2026-12-03 00:00),
        );
        let fake = Fake {
            cache: vec![trip, offsite, night],
            ..Fake::default()
        };
        let slot = Mutex::new(Slot::default());
        let work = accounts(&["work"]);
        let (from, to) = (date!(2026 - 11 - 30), date!(2026 - 12 - 07));
        let view = read(&slot, &fake, &work, from, to, false).await;
        let bar = |key: &str, first, days, row, before| EventBar {
            key: key.to_owned(),
            first,
            days,
            row,
            before,
            after: false,
        };
        assert_eq!(
            view.bars,
            [
                bar("google:work/trip", 0, 3, 0, true),
                bar("google:work/off", 2, 1, 1, false),
            ]
        );
        let whens =
            |day: &DayView| -> Vec<String> { day.all_day.iter().map(|e| e.when.clone()).collect() };
        let own = "Sun 29 Nov – Wed 2 Dec, All day";
        assert_eq!(whens(&view.days[0]), [own]);
        assert_eq!(whens(&view.days[2]), [own, "Wed 2 Dec, All day"]);
        // A timed event over midnight says the day of each of its blocks, as before.
        let block = |day: usize| view.days[day].timed[0].event.as_ref().unwrap().when.clone();
        assert_eq!(block(2), "Wed 2 Dec, 23:00–01:00");
        assert_eq!(block(3), "Thu 3 Dec, 23:00–01:00");
        let (from, to) = (date!(2026 - 12 - 02), date!(2026 - 12 - 03));
        let day = read(&slot, &fake, &work, from, to, false).await;
        assert_eq!(whens(&day.days[0]), [own, "Wed 2 Dec, All day"]);
    }

    // AC-4: Day view of Wednesday draws no line; the 9:00 event of Tuesday is past at 11:20.
    #[tokio::test]
    async fn now_line_only_on_today() {
        let fake = Fake {
            cache: vec![event(
                "google:work",
                "a",
                "Stand-up",
                utc_datetime!(2026-12-01 08:00),
                utc_datetime!(2026-12-01 08:15),
            )],
            ..Fake::default()
        };
        let slot = Mutex::new(Slot::default());
        let a = accounts(&["work"]);
        let tue = read(
            &slot,
            &fake,
            &a,
            date!(2026 - 12 - 01),
            date!(2026 - 12 - 02),
            false,
        )
        .await;
        assert!(tue.days[0].timed[0].past);
        let wed = read(
            &slot,
            &fake,
            &a,
            date!(2026 - 12 - 02),
            date!(2026 - 12 - 03),
            false,
        )
        .await;
        assert_eq!(wed.days[0].now, None);
        assert!(!wed.days[0].today);
    }

    // R-6: with two accounts, each event carries its account's label as a word.
    #[tokio::test]
    async fn account_word_with_two_accounts() {
        let fake = Fake {
            cache: vec![event(
                "google:work",
                "a",
                "Team call",
                utc_datetime!(2026-12-01 14:00),
                utc_datetime!(2026-12-01 15:00),
            )],
            ..Fake::default()
        };
        let slot = Mutex::new(Slot::default());
        let view = read(
            &slot,
            &fake,
            &accounts(&["personal", "work"]),
            date!(2026 - 12 - 01),
            date!(2026 - 12 - 02),
            false,
        )
        .await;
        assert_eq!(
            view.days[0].timed[0]
                .event
                .as_ref()
                .unwrap()
                .account
                .as_deref(),
            Some("work")
        );
    }

    // Issue #1363, AC-1: the first account has the first colour and the second the other,
    // whatever the events' order; a third repeats the first. An event of an account no longer
    // connected has the first.
    #[tokio::test]
    async fn issue1363_ac1_a_colour_per_account() {
        let at = |account: &str, id: &str, hour: u8| {
            let start = utc_datetime!(2026-12-01 08:00) + time::Duration::hours(i64::from(hour));
            event(account, id, id, start, start + time::Duration::minutes(30))
        };
        let fake = Fake {
            cache: vec![
                at("google:family", "a", 1),
                at("google:work", "b", 2),
                at("google:personal", "c", 3),
                at("google:gone", "d", 4),
            ],
            ..Fake::default()
        };
        let slot = Mutex::new(Slot::default());
        let view = read(
            &slot,
            &fake,
            &accounts(&["personal", "work", "family"]),
            date!(2026 - 12 - 01),
            date!(2026 - 12 - 02),
            false,
        )
        .await;
        let colours: Vec<_> = view.days[0]
            .timed
            .iter()
            .map(|t| t.event.as_ref().unwrap())
            .map(|e| (e.title.as_str(), e.colour))
            .collect();
        assert_eq!(colours, [("a", 0), ("b", 1), ("c", 0), ("d", 0)]);
    }

    // AC-6: inside the cache no call is made, even when the page asks for the fetch.
    #[tokio::test]
    async fn no_call_inside_the_cache() {
        let fake = Fake::default();
        let slot = Mutex::new(Slot::default());
        let a = accounts(&["personal", "work"]);
        for fetch in [false, true] {
            let view = read(
                &slot,
                &fake,
                &a,
                date!(2026 - 12 - 01),
                date!(2026 - 12 - 02),
                fetch,
            )
            .await;
            assert!(!view.outside);
        }
        assert_eq!(fake.calls.load(Ordering::SeqCst), 0);
    }

    // AC-6: three weeks ahead and ten weeks back each make one call per account, for that
    // range; the read without `fetch` makes none; away and back makes the call again.
    #[tokio::test]
    async fn one_call_per_account_per_range() {
        let fake = Fake {
            remote: vec![event(
                "google:work",
                "far",
                "Dentist",
                utc_datetime!(2026-12-22 09:00),
                utc_datetime!(2026-12-22 10:00),
            )],
            ..Fake::default()
        };
        let slot = Mutex::new(Slot::default());
        let a = accounts(&["personal", "work"]);
        let (from, to) = (date!(2026 - 12 - 22), date!(2026 - 12 - 23));
        let shown = read(&slot, &fake, &a, from, to, false).await;
        assert!(shown.outside && !shown.fetched);
        assert_eq!(fake.calls.load(Ordering::SeqCst), 0);
        let filled = read(&slot, &fake, &a, from, to, true).await;
        assert!(filled.fetched && !filled.stale);
        assert_eq!(fake.calls.load(Ordering::SeqCst), 2);
        assert_eq!(filled.days[0].timed.len(), 1);
        // Shown again without moving: the slot answers, no call.
        let again = read(&slot, &fake, &a, from, to, false).await;
        assert!(again.fetched);
        assert_eq!(again.days[0].timed.len(), 1);
        assert_eq!(fake.calls.load(Ordering::SeqCst), 2);
        // Ten weeks back.
        let back = (date!(2026 - 09 - 22), date!(2026 - 09 - 23));
        read(&slot, &fake, &a, back.0, back.1, true).await;
        assert_eq!(fake.calls.load(Ordering::SeqCst), 4);
        // Away and back: fetched again (R-14).
        let returned = read(&slot, &fake, &a, from, to, false).await;
        assert!(!returned.fetched);
        read(&slot, &fake, &a, from, to, true).await;
        assert_eq!(fake.calls.load(Ordering::SeqCst), 6);
        let ranges = fake.ranges.lock().unwrap().clone();
        assert!(
            ranges
                .iter()
                .all(|(_, f, t)| (*f, *t) == (from, to) || (*f, *t) == back)
        );
    }

    // AC-6, R-15: a fetch whose range is no longer shown when it answers is dropped.
    #[tokio::test]
    async fn stale_answer_dropped() {
        let fake = Fake {
            remote: vec![event(
                "google:work",
                "far",
                "Dentist",
                utc_datetime!(2026-12-22 09:00),
                utc_datetime!(2026-12-22 10:00),
            )],
            wait_ms: 50,
            ..Fake::default()
        };
        let slot = Mutex::new(Slot::default());
        let a = accounts(&["work"]);
        let (from, to) = (date!(2026 - 12 - 22), date!(2026 - 12 - 23));
        let (late, _) = tokio::join!(read(&slot, &fake, &a, from, to, true), async {
            tokio::time::sleep(StdDuration::from_millis(10)).await;
            read(
                &slot,
                &fake,
                &a,
                date!(2026 - 12 - 29),
                date!(2026 - 12 - 30),
                false,
            )
            .await
        });
        assert!(late.stale);
        assert!(slot.lock().unwrap().fetched(from, to).is_none());
        assert!(!slot.lock().unwrap().holds_events());
    }

    // R-14, R-22: leaving the section drops the fetched range at once.
    #[tokio::test]
    async fn leaving_drops_the_fetched_range() {
        let fake = Fake {
            remote: vec![event(
                "google:work",
                "far",
                "Dentist",
                utc_datetime!(2026-12-22 09:00),
                utc_datetime!(2026-12-22 10:00),
            )],
            ..Fake::default()
        };
        let slot = Mutex::new(Slot::default());
        let a = accounts(&["work"]);
        read(
            &slot,
            &fake,
            &a,
            date!(2026 - 12 - 22),
            date!(2026 - 12 - 23),
            true,
        )
        .await;
        assert!(slot.lock().unwrap().holds_events());
        slot.lock().unwrap().clear();
        assert!(!slot.lock().unwrap().holds_events());
    }

    // R-15, design.md: the slot keeps one range; every move outdates the fetch running.
    #[test]
    fn slot_keeps_one_range() {
        let mut slot = Slot::default();
        let a = (date!(2026 - 12 - 22), date!(2026 - 12 - 23));
        let b = (date!(2026 - 12 - 23), date!(2026 - 12 - 24));
        let first = slot.begin(a.0, a.1);
        let second = slot.begin(a.0, a.1);
        assert!(!slot.fill(first, Fetched::default()));
        assert!(slot.fill(second, Fetched::default()));
        assert!(slot.fetched(a.0, a.1).is_some());
        slot.show(b.0, b.1);
        assert!(slot.fetched(a.0, a.1).is_none());
        let third = slot.begin(b.0, b.1);
        slot.clear();
        assert!(!slot.fill(third, Fetched::default()));
        assert!(slot.fetched(b.0, b.1).is_none());
    }

    // AC-7: a failed fetch names its account and shows the range's tasks; offline says so.
    #[tokio::test]
    async fn failed_and_offline() {
        let day = date!(2026 - 12 - 22);
        let mut fake = Fake {
            tasks: vec![task(1, "Book the dentist", day, None)],
            fail: Some("Google answered 503"),
            ..Fake::default()
        };
        let a = accounts(&["work"]);
        let slot = Mutex::new(Slot::default());
        let view = read(&slot, &fake, &a, day, day + Duration::days(1), true).await;
        assert_eq!(view.failed, vec!["work".to_owned()]);
        assert!(!view.offline);
        assert_eq!(view.days[0].tasks.len(), 1);
        fake.fail = Some("error sending request for url");
        let slot = Mutex::new(Slot::default());
        let view = read(&slot, &fake, &a, day, day + Duration::days(1), true).await;
        assert!(view.offline);
        assert!(view.failed.is_empty());
        assert_eq!(view.days[0].tasks.len(), 1);
    }

    /// The view of one day outside the cache for the account `work`, whose fetch ends in `error`.
    async fn fetch_ending_in(error: SyncError) -> RangeView {
        let fake = Fake {
            error: Some(error),
            ..Fake::default()
        };
        let slot = Mutex::new(Slot::default());
        let day = date!(2026 - 12 - 22);
        read(
            &slot,
            &fake,
            &accounts(&["work"]),
            day,
            day + Duration::days(1),
            true,
        )
        .await
    }

    // AC-25, R-21a (owner's live check of AC-20, 5 December 2026): a fetch Google refuses for the
    // account's sign-in shows the sign-in line with Sign in, not "Could not reach".
    #[tokio::test]
    async fn a_refused_sign_in_shows_the_sign_in_line() {
        let view = fetch_ending_in(SyncError::SignInAgain).await;
        assert_eq!(view.sign_in, vec!["work".to_owned()]);
        assert!(view.failed.is_empty() && view.scope_missing.is_empty() && !view.offline);
    }

    // AC-25, R-21a: a fetch the account's grant does not allow (insufficient scope) has a line of its own,
    // not "Could not reach".
    #[tokio::test]
    async fn a_missing_scope_has_its_own_line() {
        let view = fetch_ending_in(SyncError::ScopeMissing("insufficient scope".to_owned())).await;
        assert_eq!(view.scope_missing, vec!["work".to_owned()]);
        assert!(view.failed.is_empty() && view.sign_in.is_empty() && !view.offline);
    }

    // AC-25, R-21a, R-14: a failed fetch's warning names the kind of error, never its words, which may quote
    // what the server answered.
    #[tokio::test]
    async fn a_failed_fetch_logs_the_kind_of_error_only() {
        use tracing::instrument::WithSubscriber;
        let cases: [(SyncError, &str); 9] = [
            (SyncError::SignInAgain, "sign-in"),
            (
                SyncError::NeedsUser(hyperme_core::health::ServerState::NeedsOk),
                "approval",
            ),
            (SyncError::ScopeMissing("Dentist".to_owned()), "scope"),
            (SyncError::Failed(TOOK_TOO_LONG.to_owned()), "timeout"),
            (
                SyncError::Failed("list_events answered with an error".to_owned()),
                "server error",
            ),
            (
                SyncError::Failed("list_events: expected a list of items at \"events\"".to_owned()),
                "unreadable answer",
            ),
            (
                SyncError::Failed("could not reach the server: Dentist at noon".to_owned()),
                "transport",
            ),
            (
                SyncError::Failed("error sending request for url: Dentist".to_owned()),
                "offline",
            ),
            (
                SyncError::Failed("Dentist answered 503".to_owned()),
                "other",
            ),
        ];
        register_fetch_logs();
        for (error, kind) in cases {
            let fake = Fake {
                error: Some(error),
                ..Fake::default()
            };
            let slot = Mutex::new(Slot::default());
            let lines = Arc::new(Mutex::new(Vec::<String>::new()));
            let dispatch = tracing::Dispatch::new(Capture(lines.clone()));
            let day = date!(2026 - 12 - 22);
            read(
                &slot,
                &fake,
                &accounts(&["work"]),
                day,
                day + Duration::days(1),
                true,
            )
            .with_subscriber(dispatch)
            .await;
            let text = lines.lock().unwrap().join("\n");
            assert!(text.contains(&format!("error={kind:?}")), "{kind}: {text}");
            assert!(!text.contains("Dentist"), "{text}");
        }
    }

    /// The owner's retest after PR 555: a failed fetch's warning reaches the warnings file
    /// (`~/Library/Logs/HyperMe/warnings.log`) through the app's own subscriber, which keeps
    /// only HyperMe's targets: a line with the kind, never the error's words.
    #[tokio::test]
    async fn a_failed_fetch_reaches_the_warnings_file() {
        use hyperme_core::warnings::{LineSink, WarningsLayer};
        use tracing::instrument::WithSubscriber;
        struct File(Arc<Mutex<Vec<String>>>);
        impl LineSink for File {
            fn write_line(&self, line: &str) {
                self.0.lock().unwrap().push(line.to_owned());
            }
        }
        register_fetch_logs();
        let file = Arc::new(Mutex::new(Vec::<String>::new()));
        let warnings = WarningsLayer::new(Arc::new(File(file.clone())), None);
        let dispatch = hyperme_core::trace::subscriber_layers(Vec::new(), warnings, Vec::new());
        let fake = Fake {
            error: Some(SyncError::Failed(TOOK_TOO_LONG.to_owned())),
            ..Fake::default()
        };
        let day = date!(2026 - 12 - 22);
        read(
            &Mutex::new(Slot::default()),
            &fake,
            &accounts(&["personal"]),
            day,
            day + Duration::days(1),
            true,
        )
        .with_subscriber(dispatch)
        .await;
        let lines = file.lock().unwrap().join("\n");
        assert!(lines.contains("range fetch failed"), "{lines}");
        assert!(lines.contains("account=personal"), "{lines}");
        assert!(lines.contains("error=timeout"), "{lines}");
    }

    /// The timed events shown in `view`, by title.
    fn shown(view: &RangeView) -> Vec<String> {
        view.days
            .iter()
            .flat_map(|d| {
                d.timed
                    .iter()
                    .filter_map(|t| t.event.as_ref().map(|e| e.title.clone()))
            })
            .collect()
    }

    /// The week 7 to 14 December reaches outside the cache (which ends on the 8th) but holds
    /// two of its days; `cached` is in the cache on the 8th.
    fn week_past_the_cache(cached: Event, remote: Vec<Event>, fail: Option<&'static str>) -> Fake {
        Fake {
            cache: vec![cached],
            remote,
            fail,
            ..Fake::default()
        }
    }

    fn standup(status: Option<&str>) -> Event {
        let mut e = event(
            "google:work",
            "standup",
            "Standup",
            utc_datetime!(2026-12-08 09:00),
            utc_datetime!(2026-12-08 09:15),
        );
        e.status = status.map(str::to_owned);
        e
    }

    // R-13, R-16 (owner's live check of AC-20, 5 December 2026): an event deleted in Google
    // is gone from a fetched range at once, even on a day the cache still holds it (the
    // cache is refreshed only by the sync, every 30 minutes).
    #[tokio::test]
    async fn a_fetched_range_drops_an_event_deleted_in_google() {
        let fake = week_past_the_cache(standup(None), Vec::new(), None);
        let slot = Mutex::new(Slot::default());
        let a = accounts(&["work"]);
        let (from, to) = (date!(2026 - 12 - 07), date!(2026 - 12 - 14));
        let view = read(&slot, &fake, &a, from, to, true).await;
        assert!(view.outside && view.fetched && view.failed.is_empty());
        assert!(shown(&view).is_empty(), "{:?}", shown(&view));
    }

    // The same when Google answers it as cancelled: the fetched copy wins over the cache's.
    #[tokio::test]
    async fn a_fetched_range_drops_an_event_cancelled_in_google() {
        let fake = week_past_the_cache(standup(None), vec![standup(Some("cancelled"))], None);
        let slot = Mutex::new(Slot::default());
        let a = accounts(&["work"]);
        let (from, to) = (date!(2026 - 12 - 07), date!(2026 - 12 - 14));
        let view = read(&slot, &fake, &a, from, to, true).await;
        assert!(shown(&view).is_empty(), "{:?}", shown(&view));
    }

    // Issue #615, AC-5: Google withheld Tuesday 8 December. Its cached event stays, another
    // day's cached event deleted in Google is gone, the line names the day, and no "Could not
    // reach" line shows.
    #[tokio::test]
    async fn a_withheld_day_keeps_its_cached_events_and_says_so() {
        let mut deleted = standup(None);
        deleted.id = "deleted".to_owned();
        deleted.title = "Deleted".to_owned();
        deleted.start = utc_datetime!(2026-12-10 09:00);
        deleted.end = utc_datetime!(2026-12-10 09:30);
        let fake = Fake {
            cache: vec![standup(None), deleted],
            withheld: vec![date!(2026 - 12 - 08)],
            ..Fake::default()
        };
        let slot = Mutex::new(Slot::default());
        let a = accounts(&["work"]);
        let (from, to) = (date!(2026 - 12 - 07), date!(2026 - 12 - 14));
        let view = read(&slot, &fake, &a, from, to, true).await;
        assert!(view.failed.is_empty(), "{:?}", view.failed);
        assert_eq!(shown(&view), vec!["Standup".to_owned()]);
        assert_eq!(view.withheld, vec!["Tue 8 Dec".to_owned()]);
    }

    // Issue #615, AC-5: inside the cache nothing is fetched; the days the last sync found
    // withheld give the line, only those in the range and of a calendar account.
    #[tokio::test]
    async fn the_last_syncs_withheld_days_show_inside_the_cache() {
        let fake = Fake {
            marks: vec![
                ("google:work".to_owned(), date!(2026 - 12 - 02)),
                ("google:work".to_owned(), date!(2026 - 12 - 20)),
                ("google:gone".to_owned(), date!(2026 - 12 - 03)),
            ],
            ..Fake::default()
        };
        let slot = Mutex::new(Slot::default());
        let a = accounts(&["work"]);
        let view = read(
            &slot,
            &fake,
            &a,
            date!(2026 - 12 - 01),
            date!(2026 - 12 - 08),
            false,
        )
        .await;
        assert_eq!(view.withheld, vec!["Wed 2 Dec".to_owned()]);
    }

    // Review of PR 616: a range fetch that answered replaces the last sync's withheld days for
    // that account, so the line never names a day Google answered this time.
    #[tokio::test]
    async fn a_fresh_answer_replaces_the_last_syncs_days() {
        let fake = Fake {
            marks: vec![("google:work".to_owned(), date!(2026 - 12 - 08))],
            ..Fake::default()
        };
        let slot = Mutex::new(Slot::default());
        let a = accounts(&["work"]);
        let view = read(
            &slot,
            &fake,
            &a,
            date!(2026 - 12 - 07),
            date!(2026 - 12 - 14),
            true,
        )
        .await;
        assert!(view.withheld.is_empty(), "{:?}", view.withheld);
    }

    // A fetch that failed keeps the cache's events for that account, with the failed line.
    #[tokio::test]
    async fn a_failed_fetch_keeps_the_cached_events() {
        let fake = week_past_the_cache(standup(None), Vec::new(), Some("Google answered 503"));
        let slot = Mutex::new(Slot::default());
        let a = accounts(&["work"]);
        let (from, to) = (date!(2026 - 12 - 07), date!(2026 - 12 - 14));
        let view = read(&slot, &fake, &a, from, to, true).await;
        assert_eq!(view.failed, vec!["work".to_owned()]);
        assert_eq!(shown(&view), vec!["Standup".to_owned()]);
    }

    // Per account (review of PR 553): `work` answers without its deleted event, `personal` fails
    // and keeps its cached event, with its line.
    #[tokio::test]
    async fn each_account_that_answers_replaces_only_its_own_cached_events() {
        struct OneFails(Fake);
        impl Source for OneFails {
            fn cached(&self, from: UtcDateTime, to: UtcDateTime) -> Result<Vec<Event>, String> {
                self.0.cached(from, to)
            }
            fn tasks(&self, from: Date, to: Date) -> Result<Vec<Task>, String> {
                self.0.tasks(from, to)
            }
            async fn fetch(
                &self,
                account: &str,
                from: Date,
                to: Date,
            ) -> Result<RangeEvents, SyncError> {
                if account == "google:personal" {
                    return Err(SyncError::Failed("Google answered 503".to_owned()));
                }
                self.0.fetch(account, from, to).await
            }
        }
        let mut lunch = standup(None);
        lunch.account = "google:personal".to_owned();
        lunch.id = "lunch".to_owned();
        lunch.title = "Lunch".to_owned();
        let source = OneFails(Fake {
            cache: vec![standup(None), lunch],
            ..Fake::default()
        });
        let slot = Mutex::new(Slot::default());
        let a = accounts(&["personal", "work"]);
        let (from, to) = (date!(2026 - 12 - 07), date!(2026 - 12 - 14));
        let view = read_range(
            &slot,
            &source,
            Ask {
                from,
                to,
                fetch: true,
                now: NOW,
                zone: &Plus1,
                accounts: &a,
                freshness: String::new(),
            },
        )
        .await
        .expect("range");
        assert_eq!(view.failed, vec!["personal".to_owned()]);
        assert_eq!(shown(&view), vec!["Lunch".to_owned()]);
    }

    // AC-8: no account shows the connect state and the tasks; an account that needs a new
    // sign-in keeps its cached events, is named, and is never fetched.
    #[tokio::test]
    async fn no_account_and_sign_in() {
        let fake = Fake {
            cache: vec![event(
                "google:work",
                "a",
                "Team call",
                utc_datetime!(2026-12-01 14:00),
                utc_datetime!(2026-12-01 15:00),
            )],
            tasks: vec![task(1, "Book the dentist", date!(2026 - 12 - 22), None)],
            ..Fake::default()
        };
        let slot = Mutex::new(Slot::default());
        let none = read(
            &slot,
            &fake,
            &[],
            date!(2026 - 12 - 22),
            date!(2026 - 12 - 23),
            true,
        )
        .await;
        assert!(none.no_account);
        assert_eq!(none.days[0].tasks.len(), 1);
        assert_eq!(fake.calls.load(Ordering::SeqCst), 0);

        let mut a = accounts(&["work"]);
        a[0].sign_in = true;
        let cached = read(
            &slot,
            &fake,
            &a,
            date!(2026 - 12 - 01),
            date!(2026 - 12 - 02),
            false,
        )
        .await;
        assert_eq!(cached.sign_in, vec!["work".to_owned()]);
        assert_eq!(cached.days[0].timed.len(), 1);
        let outside = read(
            &slot,
            &fake,
            &a,
            date!(2026 - 12 - 22),
            date!(2026 - 12 - 23),
            true,
        )
        .await;
        assert_eq!(fake.calls.load(Ordering::SeqCst), 0);
        assert!(outside.fetched);
    }

    // AC-5, AC-10: only an https link opens; any other shows as text. No row carries a URL
    // that opens.
    #[test]
    fn only_https_links_open() {
        let mut meet = event(
            "google:work",
            "a",
            "Team call",
            utc_datetime!(2026-12-01 14:00),
            utc_datetime!(2026-12-01 15:00),
        );
        meet.url = Some("https://meet.example.com/abc".to_owned());
        let mut odd = meet.clone();
        odd.id = "b".to_owned();
        odd.url = Some("javascript:alert(1)".to_owned());
        let mut page = meet.clone();
        page.id = "c".to_owned();
        page.url = Some("https://calendar.google.com/event?eid=x".to_owned());
        let events = vec![meet.clone(), odd.clone(), page.clone()];
        assert_eq!(
            link_to_open(&events, "google:work/a"),
            Some("https://meet.example.com/abc")
        );
        assert_eq!(link_to_open(&events, "google:work/b"), None);
        assert_eq!(link_to_open(&events, "google:work/zzz"), None);
        let row = event_row(&odd, date!(2026 - 12 - 01), &[], &Plus1);
        assert!(!row.join && !row.google);
        assert_eq!(row.link_text.as_deref(), Some("javascript:alert(1)"));
        let row = event_row(&page, date!(2026 - 12 - 01), &[], &Plus1);
        assert!(row.google && !row.join && row.link_text.is_none());
        let json =
            serde_json::to_string(&event_row(&meet, date!(2026 - 12 - 01), &[], &Plus1)).unwrap();
        assert!(!json.contains("https://"), "{json}");
    }

    // R-14: the trace of a fetch holds the range, the account label and the count, never a
    // title or a link.
    #[tokio::test]
    async fn fetch_logs_no_event_text() {
        use tracing::instrument::WithSubscriber;
        let mut far = event(
            "google:work",
            "far",
            "Dentist appointment",
            utc_datetime!(2026-12-22 09:00),
            utc_datetime!(2026-12-22 10:00),
        );
        far.url = Some("https://meet.example.com/secret".to_owned());
        let fake = Fake {
            remote: vec![far],
            ..Fake::default()
        };
        let slot = Mutex::new(Slot::default());
        let a = accounts(&["work"]);
        // The fetch's call sites are registered before the dispatcher is made, so making it
        // sets their interest and no other thread can turn them off for this test.
        register_fetch_logs();
        let lines = Arc::new(Mutex::new(Vec::<String>::new()));
        let dispatch = tracing::Dispatch::new(Capture(lines.clone()));
        read(
            &slot,
            &fake,
            &a,
            date!(2026 - 12 - 22),
            date!(2026 - 12 - 23),
            true,
        )
        .with_subscriber(dispatch)
        .await;
        let text = lines.lock().unwrap().join("\n");
        assert!(text.contains("work") && text.contains("events=1"), "{text}");
        assert!(
            !text.contains("Dentist") && !text.contains("meet.example"),
            "{text}"
        );
    }

    use std::sync::Arc;

    /// A subscriber that writes each event's fields as `name=value`.
    struct Capture(Arc<Mutex<Vec<String>>>);

    struct Fields(String);
    impl tracing::field::Visit for Fields {
        fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
            self.0.push_str(&format!("{}={:?} ", field.name(), value));
        }
    }

    impl tracing::Subscriber for Capture {
        fn enabled(&self, _: &tracing::Metadata<'_>) -> bool {
            true
        }
        fn new_span(&self, _: &tracing::span::Attributes<'_>) -> tracing::span::Id {
            tracing::span::Id::from_u64(1)
        }
        fn record(&self, _: &tracing::span::Id, _: &tracing::span::Record<'_>) {}
        fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
        fn event(&self, event: &tracing::Event<'_>) {
            let mut fields = Fields(String::new());
            event.record(&mut fields);
            self.0.lock().unwrap().push(fields.0);
        }
        fn enter(&self, _: &tracing::span::Id) {}
        fn exit(&self, _: &tracing::span::Id) {}
    }

    // AC-7: ⌘R while a sync runs starts no second one; after it ends, one may start.
    #[test]
    fn one_refresh_at_a_time() {
        let mut refresh = Refresh::default();
        let t = Instant::now();
        assert!(refresh.start(t));
        assert!(refresh.running(t));
        assert!(!refresh.start(t + StdDuration::from_secs(5)));
        refresh.end();
        assert!(refresh.start(t + StdDuration::from_secs(6)));
        // A sync that never reported its end stops counting after the limit.
        assert!(refresh.start(t + StdDuration::from_secs(6) + REFRESH_LIMIT));
    }

    // R-17, R-19: only the calendar sync's end lets ⌘R start again and reloads Calendar; another
    // job's end (mail, a tracker) leaves a running refresh as it is.
    #[test]
    fn only_the_calendar_sync_ends_a_refresh() {
        let mut refresh = Refresh::default();
        let t = Instant::now();
        assert!(refresh.start(t));
        assert!(!refresh.ended("sync:google-mail"));
        assert!(refresh.running(t));
        assert!(refresh.ended(SYNC_JOB));
        assert!(!refresh.running(t));
        // A calendar sync the scheduler ran on its own still reloads an open Calendar.
        assert!(refresh.ended(SYNC_JOB));
    }

    #[test]
    fn freshness_lines() {
        let at = utc_datetime!(2026-12-01 08:41);
        assert_eq!(freshness(true, Some((at, true)), &Plus1), "Updating…");
        assert_eq!(freshness(false, Some((at, true)), &Plus1), "Updated 09:41");
        assert_eq!(
            freshness(false, Some((at, false)), &Plus1),
            "Calendar may be out of date"
        );
        assert_eq!(freshness(false, None, &Plus1), "");
    }

    #[test]
    fn cache_days_and_names() {
        let today = date!(2026 - 12 - 01);
        assert!(in_cache(today - Duration::days(1), today, today));
        assert!(in_cache(
            today + Duration::days(7),
            today + Duration::days(8),
            today
        ));
        assert!(!in_cache(
            today + Duration::days(8),
            today + Duration::days(9),
            today
        ));
        assert!(!in_cache(today - Duration::days(2), today, today));
        // A week that reaches past the cache is outside.
        assert!(!in_cache(
            date!(2026 - 12 - 07),
            date!(2026 - 12 - 14),
            today
        ));
        assert_eq!(parse_view("day"), Some(View::Day));
        assert_eq!(parse_view("month"), None);
        assert_eq!(view_name(View::Week), "week");
        assert_eq!(parse_day("2026-12-03"), Some(date!(2026 - 12 - 03)));
        assert_eq!(parse_day("3 Dec"), None);
        assert_eq!(
            title(date!(2026 - 11 - 30), date!(2026 - 12 - 07)),
            "30 November – 6 December 2026"
        );
        assert_eq!(
            title(date!(2026 - 12 - 07), date!(2026 - 12 - 14)),
            "7 – 13 December 2026"
        );
        // Issue #1363, AC-7: across two years the months are short.
        assert_eq!(
            title(date!(2026 - 12 - 28), date!(2027 - 01 - 04)),
            "28 Dec 2026 – 3 Jan 2027"
        );
    }

    // A range is a day or a week; anything else is refused.
    #[tokio::test]
    async fn refuses_long_ranges() {
        let fake = Fake::default();
        let slot = Mutex::new(Slot::default());
        let result = read_range(
            &slot,
            &fake,
            Ask {
                from: date!(2026 - 12 - 01),
                to: date!(2026 - 12 - 31),
                fetch: true,
                now: NOW,
                zone: &Plus1,
                accounts: &[],
                freshness: String::new(),
            },
        )
        .await;
        assert!(result.is_err());
    }
}
