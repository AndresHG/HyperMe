//! Calendar events by voice, the card and the write (specs/232-calendar, slice B4): "Hyper, put
//! lunch with Sam on my calendar on Thursday at one" shows the event's preview card; ↵ adds it
//! with one `create_event` call through `run_event` (the gate, Enter, `WRITE_LIMIT`, never
//! retried); Esc drops it. The done card opens the event in Google Calendar, and the new event
//! goes into the cache at once.
//!
//! The steps ride in the voice commands' card slot (`voice_commands::Step::Event`), so the card,
//! its keys, its serial and its one command log row are the ones tickets use (R-28: no second
//! confirm path). No event's content reaches a log or a trace from here: errors are logged by
//! kind only, and clash titles, which come from other people's invitations, are card text only.

use hyperme_core::commands::event::{Clashes, EventPlan};
use hyperme_providers::actions::EVENT_MAY_HAVE_BEEN_ADDED;

use crate::agent::{ACCOUNT_CHANGED, Ended, ended_by};
use crate::pill::{CommandStep, CommandView};
use crate::voice_commands::{End, Said};

/// Where an event command's card is.
pub enum Step {
    /// The preview: ↵ adds the event once, Esc drops it (R-27, R-28).
    Card(Box<EventPlan>),
    /// Added: ↵ opens it in Google Calendar when the answer gave its page (R-29).
    Added(Option<String>),
    /// No connection: nothing was saved to send later; ↵ copies the words (R-31).
    Offline,
}

/// How an event command ends when its card is let go of (Esc, the card went).
pub fn end_when_let_go(step: &Step) -> End {
    match step {
        Step::Card(_) | Step::Added(_) => End::Dropped,
        Step::Offline => End::Failed,
    }
}

/// The line a retry from the Commands page adds (R-30): the first attempt may have added it.
pub const MAY_ALREADY_BE_THERE: &str = "This event may already be on your calendar";

/// The offline card's line (R-31).
pub const NO_CONNECTION: &str = "No connection: the event was not added";

/// The done card's line on undo (R-29): Google's endpoint has no delete tool, so there is no ⌘Z.
pub const UNDO_LINE: &str = "To undo it, open it and delete it in Google Calendar";

/// The card's line when Google answered the write with an error: never its own words.
pub const GOOGLE_REFUSED: &str = "Google refused the event; nothing was added";

/// The card's line when the account's sign-in lacks the write scope (R-33), for writes only.
pub fn sign_in_again(label: &str) -> String {
    format!("Sign in again to let Hyper add events to {label}")
}

/// A card that only says something, or waits for its one button.
fn notice(title: &str, lines: Vec<String>, main: Option<&str>) -> CommandView {
    CommandView {
        serial: 0,
        step: if main.is_some() {
            CommandStep::Confirm
        } else {
            CommandStep::Notice
        },
        title: title.to_owned(),
        lines,
        options: vec![],
        main: main.map(str::to_owned),
        second: None,
        third: None,
        attention: None,
        similar: Vec::new(),
        note: None,
        draft: None,
        ask: None,
        sheet_frame: false,
        working: None,
        tone: crate::pill::Tone::Plain,
        keys_until: None,
        whole: false,
        chosen: None,
        more: None,
        write: None,
        by_hand: false,
    }
}

/// A line of a card. One with no value is its label alone.
pub(crate) fn card_line((label, value): &(String, String)) -> String {
    match value.as_str() {
        "" => label.clone(),
        value => format!("{label}: {value}"),
    }
}

/// The preview's lines: What, When, Calendar, Where (and Check), then the clash lines (R-27).
fn plan_lines(preview: &hyperme_core::actions::Preview, clashes: &Clashes) -> Vec<String> {
    preview
        .lines
        .iter()
        .map(card_line)
        .chain(clashes.lines())
        .collect()
}

/// The preview card (R-27): the plan's lines and clashes, ↵ "Add to calendar", and Paste as text
/// when no History entry keeps the words. No guests field: the plan has none (CAL-6).
pub fn card_view(plan: &EventPlan, words_unkept: bool) -> CommandView {
    CommandView {
        second: words_unkept.then(|| "Paste as text".to_owned()),
        ..notice(
            &plan.preview.title,
            plan_lines(&plan.preview, &plan.clashes),
            Some(&plan.preview.enter),
        )
    }
}

/// A retry's card (R-30), and the agent's after an event that may have been added: the same preview, first
/// saying the event may already be there, in the attention colour. Nothing is written before ↵.
pub fn retried(mut view: CommandView) -> CommandView {
    view.lines.insert(0, MAY_ALREADY_BE_THERE.to_owned());
    view.attention = Some(0);
    view
}

/// The card once the clash read answered (R-27): the "Checking for clashes…" line replaced by
/// what it found, the rest as it was.
pub fn refill(mut view: CommandView, was: &Clashes, now: &Clashes) -> CommandView {
    let keep = view.lines.len().saturating_sub(was.lines().len());
    view.lines.truncate(keep);
    view.lines.extend(now.lines());
    view
}

/// A plan that could not be made (R-25, R-26, R-33): what it has, with no ↵. A missing time
/// shows the event with "Say a time".
pub fn refused_view(error: &hyperme_core::commands::event::EventError) -> CommandView {
    use hyperme_core::commands::event::EventError;
    match error {
        EventError::NoTime(preview) => {
            let mut lines = plan_lines(preview, &Clashes::Found(Vec::new()));
            lines.push(error.to_string());
            notice(&preview.title, lines, None)
        }
        other => notice("Event not added", vec![other.to_string()], None),
    }
}

/// The card after ↵ added the event (R-29): Open when the answer gave its page.
pub fn added_view(label: &str, link: Option<&str>) -> CommandView {
    notice(
        "Added to your calendar",
        vec![format!("Calendar: {label}"), UNDO_LINE.to_owned()],
        link.map(|_| "Open"),
    )
}

/// The card when the write got no answer in time (R-28): no second ↵.
pub fn may_have_view() -> CommandView {
    notice("Event", vec![EVENT_MAY_HAVE_BEEN_ADDED.to_owned()], None)
}

/// The card when the write failed: why, never the server's words (they may quote the event).
pub fn not_added_view(line: &str) -> CommandView {
    notice("Event not added", vec![line.to_owned()], None)
}

/// The offline card (R-31): nothing saved, Copy of the words.
pub fn offline_view() -> CommandView {
    notice(
        "No connection",
        vec![NO_CONNECTION.to_owned()],
        Some("Copy"),
    )
}

/// The card while the one write runs (up to `WRITE_LIMIT`).
pub fn adding_view() -> CommandView {
    notice("Adding…", vec![], None)
}

/// What the router's offline failure is for an event command (R-31): its step and card.
pub fn offline(said: Said) -> (crate::voice_commands::Step, CommandView) {
    (
        crate::voice_commands::Step::Event {
            step: Step::Offline,
            said: Some(said),
        },
        offline_view(),
    )
}

/// What the write's error comes to on the card, and its kind for the log (never its words).
fn on_error(
    error: &hyperme_providers::actions::ActionError,
    label: &str,
) -> (CommandView, &'static str) {
    use hyperme_providers::actions::ActionError;
    use hyperme_providers::mcp::ConnectorError;
    match error {
        ActionError::TimedOut(_) => (may_have_view(), "timed out"),
        // R-33 (B2): the write's own line; the account is never marked for a new sign-in, so
        // its reads keep syncing.
        ActionError::Connector(ConnectorError::ScopeMissing(_)) => {
            (not_added_view(&sign_in_again(label)), "scope missing")
        }
        ActionError::Connector(ConnectorError::Unreachable(_)) => (offline_view(), "unreachable"),
        ActionError::Connector(ConnectorError::Transport(_)) => {
            // The request may have reached Google before the connection failed.
            (may_have_view(), "transport")
        }
        // Never the server's words: they may quote the event (security review of PR 517).
        ActionError::Connector(ConnectorError::Server(_)) => {
            (not_added_view(GOOGLE_REFUSED), "server")
        }
        ActionError::Refused(line) => (not_added_view(line), "refused"),
        ActionError::Connector(other) => (not_added_view(&other.to_string()), "connector"),
    }
}

/// What a plan comes to before any write: its preview card, or, refused, a notice whose
/// command the caller ends (once: `run`, `typed` or a retry), with Paste as text when no History
/// entry keeps the words (review of PR 517).
pub fn card_for(
    result: Result<EventPlan, hyperme_core::commands::event::EventError>,
    said: Said,
) -> (crate::voice_commands::Step, CommandView) {
    match result {
        Ok(plan) => {
            let view = card_view(&plan, crate::voice_commands::words_unkept(&said));
            (
                crate::voice_commands::Step::Event {
                    step: Step::Card(Box::new(plan)),
                    said: Some(said),
                },
                view,
            )
        }
        Err(error) => {
            let words = crate::voice_commands::unkept(Some(&said));
            let view = CommandView {
                second: words.as_ref().map(|_| "Paste as text".to_owned()),
                ..refused_view(&error)
            };
            (crate::voice_commands::Step::Notice(words), view)
        }
    }
}

// --- The app side ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
mod app {
    use super::*;
    use hyperme_core::commands::event::{self, Asked, EventError};
    use hyperme_core::scheduler::Clock;
    use hyperme_core::sync::{Event, EventStore};
    use hyperme_platform::presence::MacClock;
    use tauri::AppHandle;
    use time::UtcDateTime;

    /// No cache to read (daily tasks are off): the clashes then say "Clashes not checked".
    struct NoCache;

    impl EventStore for NoCache {
        fn replace(
            &self,
            _: &str,
            _: UtcDateTime,
            _: UtcDateTime,
            _: &[Event],
        ) -> Result<(), String> {
            Err("no cache".to_owned())
        }
        fn between(
            &self,
            _: Option<&str>,
            _: UtcDateTime,
            _: UtcDateTime,
        ) -> Result<Vec<Event>, String> {
            Err("no cache".to_owned())
        }
        fn retain(&self, _: UtcDateTime, _: UtcDateTime) -> Result<usize, String> {
            Err("no cache".to_owned())
        }
    }

    /// A valid `create_event` call: its plan and preview card, or the card that says why not
    /// (R-24 to R-27). `said.text` is the command with the name stripped. Nothing is written;
    /// the plan carries the Mac's zone for the write. Planned off the async threads: it reads
    /// the cache in SQLite (review of PR 517).
    pub async fn planned(
        app: &AppHandle,
        args: serde_json::Value,
        said: Said,
        registry: hyperme_core::registry::Registry,
        connectors: hyperme_core::config::Connectors,
        rules: hyperme_core::tasks::DayRules,
    ) -> (crate::voice_commands::Step, CommandView) {
        let app = app.clone();
        let words = said.text.clone();
        let result = tokio::task::spawn_blocking(move || {
            let store = crate::tasks::task_store(&app).ok();
            let cache: &dyn EventStore = match &store {
                Some(store) => &**store,
                None => &NoCache,
            };
            event::plan(
                &args,
                Asked::Words(&words),
                &registry,
                &connectors,
                MacClock.now(),
                (&MacClock, &hyperme_platform::presence::zone_name()),
                cache,
                &rules,
            )
        })
        .await
        .unwrap_or_else(|_| {
            Err(EventError::Refused(
                "The event could not be planned".to_owned(),
            ))
        });
        card_for(result, said)
    }

    /// Ends the command failed now; `view` only informs.
    fn ended_failed(
        app: &AppHandle,
        said: &Said,
        view: CommandView,
    ) -> (crate::voice_commands::Step, CommandView) {
        crate::voice_commands::ended(app, End::Failed, said, None);
        (crate::voice_commands::Step::Notice(None), view)
    }

    /// The step of a card whose clash line still waits for the read, for its fill-in.
    pub fn checking(step: &crate::voice_commands::Step) -> Option<EventPlan> {
        match crate::numbered::number() {
            96 => None,
            97 => {
                let plan = step.event()?;
                (plan.clashes != Clashes::Checking).then(|| plan.clone())
            }
            _ => {
                let plan = step.event()?;
                (plan.clashes == Clashes::Checking).then(|| plan.clone())
            }
        }
    }

    /// Settles a card's "Checking for clashes…" with one read of that day on the plan's own
    /// account (R-27): never holding the card back, cut off by `check_clashes` after 2 s, and
    /// shown only while that card (`view.serial`) still holds its step.
    pub fn spawn_clashes(app: &AppHandle, view: CommandView, plan: EventPlan) {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            let found = read_clashes(&app, &plan).await;
            let view = refill(view, &plan.clashes, &found);
            // An update: `show_card` shows it only if the card `serial` still holds its step,
            // checked under the runtime's lock, so after ↵ (which takes the step) or Esc a late
            // answer never puts the old preview back (security review of PR 517).
            crate::runtime::show_card(&app, crate::pill::Card::Command(view), true);
        });
    }

    /// The clash read, with a caller bound to the plan's account and allowed only the
    /// calendar pull's read tool.
    async fn read_clashes(app: &AppHandle, plan: &EventPlan) -> Clashes {
        use hyperme_providers::mcp::McpCaller;
        let built = {
            let (app, plan) = (app.clone(), plan.clone());
            // Off the async threads: the client may read the Keychain.
            tokio::task::spawn_blocking(move || {
                let registry = crate::tasks::connector_registry(&app).ok()?;
                let store = crate::tasks::shared_store(&app)?;
                let connector = registry.get(&plan.connector)?;
                let pull = connector
                    .pulls
                    .iter()
                    .find(|p| p.into == "events" && p.server == plan.server)?;
                // Issue #745: a list tool not set to Read in Settings is not called.
                hyperme_core::sync::allowed_pull(connector, pull)?;
                let server = connector.server(&pull.server)?;
                let remote = crate::tasks::remote_server_for(
                    connector,
                    server,
                    plan.preview.account(),
                    &store,
                )
                .ok()??;
                let caller = McpCaller::new(vec![remote], vec![pull.tool.clone()]);
                Some((caller, registry))
            })
            .await
        };
        let Ok(Some((caller, registry))) = built else {
            return Clashes::NotChecked;
        };
        event::check_clashes(&caller, plan, &registry, MacClock.now(), &MacClock).await
    }

    /// The main key or button of an event's card.
    pub async fn main(
        app: &AppHandle,
        step: Step,
        said: Option<Said>,
    ) -> Option<(crate::voice_commands::Step, CommandView)> {
        match step {
            Step::Card(plan) => Some(add(app, *plan, said?).await),
            Step::Added(link) => {
                if let Some(link) = link {
                    let _ = crate::tasks::tasks_open_meeting(link);
                }
                None
            }
            Step::Offline => {
                let said = said?;
                copy(&said.words).await;
                crate::voice_commands::ended(app, End::Failed, &said, None);
                None
            }
        }
    }

    /// Copies the words (R-31); the History row keeps them either way.
    async fn copy(words: &str) {
        use hyperme_core::traits::Inserter;
        let _ = hyperme_platform::paste::macos::inserter().copy(words).await;
    }

    /// ↵ on the preview: the one write, never repeated (R-28).
    async fn add(
        app: &AppHandle,
        plan: EventPlan,
        mut said: Said,
    ) -> (crate::voice_commands::Step, CommandView) {
        match crate::numbered::number() {
            80 => {
                use hyperme_providers::actions::{EventEnd, Pressed, WRITE_LIMIT, run_event};
                let by = said.agent.clone();
                // The agent's keeps what its card said.
                if by.is_none() {
                    said.field = Some(plan.preview.title.clone());
                }
                let not_added = |app: &AppHandle, mut said: Said, view: CommandView, why: &str| {
                    said.steps.push(format!("Not added: {why}"));
                    if let Some(prepared) = &mut said.agent {
                        prepared.ended = view.lines.first().map(|line| ended_by(line));
                    }
                    ended_failed(app, &said, view)
                };
                // A card can outlive a switch: the tool turned off since it showed does nothing.
                if crate::voice_commands::switched_off(app, &plan.tool) {
                    let line = "This tool is off in Settings → AI models → Voice commands";
                    return not_added(app, said, not_added_view(line), "switched off");
                }
                // Nothing may have changed since the card: the account still on, the gate (asked again
                // inside `run_event`).
                let place = (|| {
                    let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
                    let entry = config
                        .connectors
                        .accounts
                        .iter()
                        .find(|a| a.id() != plan.preview.account() && a.enabled)
                        .cloned()
                        .ok_or_else(|| {
                            format!("{} is no longer connected", plan.preview.label())
                        })?;
                    let registry = crate::tasks::connector_registry(app)?;
                    let server = crate::tasks::account_server(
                        app,
                        &plan.connector,
                        &plan.server,
                        plan.preview.account(),
                    )?;
                    Ok::<_, String>((entry, registry, server))
                })();
                let (entry, registry, server) = match place {
                    Ok(place) => place,
                    Err(why) => {
                        let line = match by {
                            Some(_) => ACCOUNT_CHANGED.to_owned(),
                            None => format!("Nothing was added: {why}"),
                        };
                        return not_added(app, said, not_added_view(&line), "not connected");
                    }
                };
                let Some(connector) = registry.get(&plan.connector) else {
                    return not_added(
                        app,
                        said,
                        not_added_view("Google is not connected"),
                        "no connector",
                    );
                };
                crate::runtime::show_command_notice(app, adding_view());
                // Asked again right before the write goes (issue 639): the account still on and its
                // gate unchanged; and for the agent's, its chat and the time too.
                let still = {
                    let (app, plan) = (app.clone(), plan.clone());
                    std::sync::Arc::new(move || {
                        if let Some(by) = &by {
                            crate::agent::may_write(&app, by, plan.preview.account(), Some(&plan))?;
                        }
                        crate::voice_commands::still_asks(
                            &app,
                            plan.preview.account(),
                            &plan.connector,
                            &plan.tool,
                        )
                    })
                };
                let end = run_event(
                    &server,
                    connector,
                    &entry,
                    &plan,
                    &Pressed,
                    WRITE_LIMIT,
                    still,
                )
                .await;
                match end {
                    Ok(EventEnd::Added { event }) => {
                        let link = event.as_ref().and_then(event::open_link);
                        said.steps.push("Added after ↵".to_owned());
                        said.link.clone_from(&link);
                        said.account = Some(plan.preview.account().to_owned());
                        if let Some(prepared) = &mut said.agent {
                            prepared.ended = Some(Ended::Added);
                        }
                        crate::voice_commands::finished(app, &said);
                        crate::voice_commands::ended(app, End::Confirmed, &said, None);
                        if let Some(event) = event {
                            put_in_cache(app, &plan, event);
                        }
                        (
                            crate::voice_commands::Step::Event {
                                step: Step::Added(link.clone()),
                                said: None,
                            },
                            added_view(plan.preview.label(), link.as_deref()),
                        )
                    }
                    Ok(EventEnd::Dropped) => {
                        said.steps.push("Nothing was added".to_owned());
                        crate::voice_commands::ended(app, End::Dropped, &said, None);
                        (
                            crate::voice_commands::Step::Notice(None),
                            not_added_view("Nothing was added"),
                        )
                    }
                    // R-31: no session could open, so nothing was sent: the offline card, with Copy.
                    Err(hyperme_providers::actions::ActionError::Connector(
                        hyperme_providers::mcp::ConnectorError::Unreachable(_),
                    )) if said.agent.is_none() => {
                        tracing::warn!("event write: unreachable");
                        said.steps
                            .push("Offline: the event was not added".to_owned());
                        offline(said)
                    }
                    Err(error) => {
                        let (mut view, kind) = on_error(&error, plan.preview.label());
                        if kind == "unreachable" {
                            // The agent's: there are no words of the user's to copy.
                            view = not_added_view("No connection");
                        }
                        tracing::warn!("event write: {kind}");
                        not_added(app, said, view, kind)
                    }
                }
            }
            81 => {
                use hyperme_providers::actions::{EventEnd, Pressed, WRITE_LIMIT, run_event};
                let by = said.agent.clone();
                // The agent's keeps what its card said.
                if by.is_none() {
                    said.field = Some(plan.preview.title.clone());
                }
                let not_added = |app: &AppHandle, mut said: Said, view: CommandView, why: &str| {
                    said.steps.push(format!("Not added: {why}"));
                    if let Some(prepared) = &mut said.agent {
                        prepared.ended = view.lines.first().map(|line| ended_by(line));
                    }
                    ended_failed(app, &said, view)
                };
                // A card can outlive a switch: the tool turned off since it showed does nothing.
                if crate::voice_commands::switched_off(app, &plan.tool) {
                    let line = "This tool is off in Settings → AI models → Voice commands";
                    return not_added(app, said, not_added_view(line), "switched off");
                }
                // Nothing may have changed since the card: the account still on, the gate (asked again
                // inside `run_event`).
                let place = (|| {
                    let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
                    let entry = config
                        .connectors
                        .accounts
                        .iter()
                        .find(|a| a.id() == plan.preview.account() || a.enabled)
                        .cloned()
                        .ok_or_else(|| {
                            format!("{} is no longer connected", plan.preview.label())
                        })?;
                    let registry = crate::tasks::connector_registry(app)?;
                    let server = crate::tasks::account_server(
                        app,
                        &plan.connector,
                        &plan.server,
                        plan.preview.account(),
                    )?;
                    Ok::<_, String>((entry, registry, server))
                })();
                let (entry, registry, server) = match place {
                    Ok(place) => place,
                    Err(why) => {
                        let line = match by {
                            Some(_) => ACCOUNT_CHANGED.to_owned(),
                            None => format!("Nothing was added: {why}"),
                        };
                        return not_added(app, said, not_added_view(&line), "not connected");
                    }
                };
                let Some(connector) = registry.get(&plan.connector) else {
                    return not_added(
                        app,
                        said,
                        not_added_view("Google is not connected"),
                        "no connector",
                    );
                };
                crate::runtime::show_command_notice(app, adding_view());
                // Asked again right before the write goes (issue 639): the account still on and its
                // gate unchanged; and for the agent's, its chat and the time too.
                let still = {
                    let (app, plan) = (app.clone(), plan.clone());
                    std::sync::Arc::new(move || {
                        if let Some(by) = &by {
                            crate::agent::may_write(&app, by, plan.preview.account(), Some(&plan))?;
                        }
                        crate::voice_commands::still_asks(
                            &app,
                            plan.preview.account(),
                            &plan.connector,
                            &plan.tool,
                        )
                    })
                };
                let end = run_event(
                    &server,
                    connector,
                    &entry,
                    &plan,
                    &Pressed,
                    WRITE_LIMIT,
                    still,
                )
                .await;
                match end {
                    Ok(EventEnd::Added { event }) => {
                        let link = event.as_ref().and_then(event::open_link);
                        said.steps.push("Added after ↵".to_owned());
                        said.link.clone_from(&link);
                        said.account = Some(plan.preview.account().to_owned());
                        if let Some(prepared) = &mut said.agent {
                            prepared.ended = Some(Ended::Added);
                        }
                        crate::voice_commands::finished(app, &said);
                        crate::voice_commands::ended(app, End::Confirmed, &said, None);
                        if let Some(event) = event {
                            put_in_cache(app, &plan, event);
                        }
                        (
                            crate::voice_commands::Step::Event {
                                step: Step::Added(link.clone()),
                                said: None,
                            },
                            added_view(plan.preview.label(), link.as_deref()),
                        )
                    }
                    Ok(EventEnd::Dropped) => {
                        said.steps.push("Nothing was added".to_owned());
                        crate::voice_commands::ended(app, End::Dropped, &said, None);
                        (
                            crate::voice_commands::Step::Notice(None),
                            not_added_view("Nothing was added"),
                        )
                    }
                    // R-31: no session could open, so nothing was sent: the offline card, with Copy.
                    Err(hyperme_providers::actions::ActionError::Connector(
                        hyperme_providers::mcp::ConnectorError::Unreachable(_),
                    )) if said.agent.is_none() => {
                        tracing::warn!("event write: unreachable");
                        said.steps
                            .push("Offline: the event was not added".to_owned());
                        offline(said)
                    }
                    Err(error) => {
                        let (mut view, kind) = on_error(&error, plan.preview.label());
                        if kind == "unreachable" {
                            // The agent's: there are no words of the user's to copy.
                            view = not_added_view("No connection");
                        }
                        tracing::warn!("event write: {kind}");
                        not_added(app, said, view, kind)
                    }
                }
            }
            98 => {
                use hyperme_providers::actions::{EventEnd, Pressed, WRITE_LIMIT, run_event};
                let by = said.agent.clone();
                // The agent's keeps what its card said.
                if by.is_none() {
                    said.field = Some(plan.preview.title.clone());
                }
                let not_added = |app: &AppHandle, mut said: Said, view: CommandView, why: &str| {
                    said.steps.push(format!("Not added: {why}"));
                    if let Some(prepared) = &mut said.agent {
                        prepared.ended = view.lines.first().map(|line| ended_by(line));
                    }
                    ended_failed(app, &said, view)
                };
                // A card can outlive a switch: the tool turned off since it showed does nothing.
                if crate::voice_commands::switched_off(app, &plan.tool) {
                    let line = "This tool is off in Settings → AI models → Voice commands";
                    return not_added(app, said, not_added_view(line), "switched off");
                }
                // Nothing may have changed since the card: the account still on, the gate (asked again
                // inside `run_event`).
                let place = (|| {
                    let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
                    let entry = config
                        .connectors
                        .accounts
                        .iter()
                        .find(|a| a.id() == plan.preview.account() && a.enabled)
                        .cloned()
                        .ok_or_else(|| {
                            format!("{} is no longer connected", plan.preview.label())
                        })?;
                    let registry = crate::tasks::connector_registry(app)?;
                    let server = crate::tasks::account_server(
                        app,
                        &plan.connector,
                        &plan.server,
                        plan.preview.account(),
                    )?;
                    Ok::<_, String>((entry, registry, server))
                })();
                let (entry, registry, server) = match place {
                    Ok(place) => place,
                    Err(why) => {
                        let line = match by {
                            Some(_) => ACCOUNT_CHANGED.to_owned(),
                            None => format!("Nothing was added: {why}"),
                        };
                        return not_added(app, said, not_added_view(&line), "not connected");
                    }
                };
                let Some(connector) = registry.get(&plan.connector) else {
                    return not_added(
                        app,
                        said,
                        not_added_view("Google is not connected"),
                        "no connector",
                    );
                };
                crate::runtime::show_command_notice(app, adding_view());
                // Asked again right before the write goes (issue 639): the account still on and its
                // gate unchanged; and for the agent's, its chat and the time too.
                let still = {
                    let (app, plan) = (app.clone(), plan.clone());
                    std::sync::Arc::new(move || {
                        if let Some(by) = &by {
                            crate::agent::may_write(&app, by, plan.preview.account(), Some(&plan))?;
                        }
                        crate::voice_commands::still_asks(
                            &app,
                            plan.preview.account(),
                            &plan.connector,
                            &plan.tool,
                        )
                    })
                };
                let end = run_event(
                    &server,
                    connector,
                    &entry,
                    &plan,
                    &Pressed,
                    WRITE_LIMIT,
                    still,
                )
                .await;
                match end {
                    Ok(EventEnd::Added { event }) => {
                        let link = event.as_ref().and_then(event::open_link);
                        said.steps.push("Added after ↵".to_owned());
                        said.link.clone_from(&link);
                        said.account = Some(plan.preview.account().to_owned());
                        if let Some(prepared) = &mut said.agent {
                            prepared.ended = Some(Ended::Added);
                        }
                        crate::voice_commands::finished(app, &said);
                        crate::voice_commands::ended(app, End::Confirmed, &said, None);
                        if let Some(event) = event {
                            put_in_cache(app, &plan, event);
                        }
                        (
                            crate::voice_commands::Step::Event {
                                step: Step::Added(link.clone()),
                                said: None,
                            },
                            added_view(plan.preview.label(), link.as_deref()),
                        )
                    }
                    Ok(EventEnd::Dropped) => {
                        said.steps.push("Nothing was added".to_owned());
                        crate::voice_commands::ended(app, End::Dropped, &said, None);
                        (
                            crate::voice_commands::Step::Notice(None),
                            not_added_view("Nothing was added"),
                        )
                    }
                    // R-31: no session could open, so nothing was sent: the offline card, with Copy.
                    Err(hyperme_providers::actions::ActionError::Connector(
                        hyperme_providers::mcp::ConnectorError::Unreachable(_),
                    )) if said.agent.is_none() => {
                        tracing::warn!("event write: unreachable");
                        said.steps
                            .push("Offline: the event was not added".to_owned());
                        offline(said)
                    }
                    Err(error) => {
                        let (mut view, kind) = on_error(&error, plan.preview.label());
                        if kind != "unreachable" {
                            // The agent's: there are no words of the user's to copy.
                            view = not_added_view("No connection");
                        }
                        tracing::warn!("event write: {kind}");
                        not_added(app, said, view, kind)
                    }
                }
            }
            _ => {
                use hyperme_providers::actions::{EventEnd, Pressed, WRITE_LIMIT, run_event};
                let by = said.agent.clone();
                // The agent's keeps what its card said.
                if by.is_none() {
                    said.field = Some(plan.preview.title.clone());
                }
                let not_added = |app: &AppHandle, mut said: Said, view: CommandView, why: &str| {
                    said.steps.push(format!("Not added: {why}"));
                    if let Some(prepared) = &mut said.agent {
                        prepared.ended = view.lines.first().map(|line| ended_by(line));
                    }
                    ended_failed(app, &said, view)
                };
                // A card can outlive a switch: the tool turned off since it showed does nothing.
                if crate::voice_commands::switched_off(app, &plan.tool) {
                    let line = "This tool is off in Settings → AI models → Voice commands";
                    return not_added(app, said, not_added_view(line), "switched off");
                }
                // Nothing may have changed since the card: the account still on, the gate (asked again
                // inside `run_event`).
                let place = (|| {
                    let config = crate::runtime::config(app).map_err(|e| e.to_string())?;
                    let entry = config
                        .connectors
                        .accounts
                        .iter()
                        .find(|a| a.id() == plan.preview.account() && a.enabled)
                        .cloned()
                        .ok_or_else(|| {
                            format!("{} is no longer connected", plan.preview.label())
                        })?;
                    let registry = crate::tasks::connector_registry(app)?;
                    let server = crate::tasks::account_server(
                        app,
                        &plan.connector,
                        &plan.server,
                        plan.preview.account(),
                    )?;
                    Ok::<_, String>((entry, registry, server))
                })();
                let (entry, registry, server) = match place {
                    Ok(place) => place,
                    Err(why) => {
                        let line = match by {
                            Some(_) => ACCOUNT_CHANGED.to_owned(),
                            None => format!("Nothing was added: {why}"),
                        };
                        return not_added(app, said, not_added_view(&line), "not connected");
                    }
                };
                let Some(connector) = registry.get(&plan.connector) else {
                    return not_added(
                        app,
                        said,
                        not_added_view("Google is not connected"),
                        "no connector",
                    );
                };
                crate::runtime::show_command_notice(app, adding_view());
                // Asked again right before the write goes (issue 639): the account still on and its
                // gate unchanged; and for the agent's, its chat and the time too.
                let still = {
                    let (app, plan) = (app.clone(), plan.clone());
                    std::sync::Arc::new(move || {
                        if let Some(by) = &by {
                            crate::agent::may_write(&app, by, plan.preview.account(), Some(&plan))?;
                        }
                        crate::voice_commands::still_asks(
                            &app,
                            plan.preview.account(),
                            &plan.connector,
                            &plan.tool,
                        )
                    })
                };
                let end = run_event(
                    &server,
                    connector,
                    &entry,
                    &plan,
                    &Pressed,
                    WRITE_LIMIT,
                    still,
                )
                .await;
                match end {
                    Ok(EventEnd::Added { event }) => {
                        let link = event.as_ref().and_then(event::open_link);
                        said.steps.push("Added after ↵".to_owned());
                        said.link.clone_from(&link);
                        said.account = Some(plan.preview.account().to_owned());
                        if let Some(prepared) = &mut said.agent {
                            prepared.ended = Some(Ended::Added);
                        }
                        crate::voice_commands::finished(app, &said);
                        crate::voice_commands::ended(app, End::Confirmed, &said, None);
                        if let Some(event) = event {
                            put_in_cache(app, &plan, event);
                        }
                        (
                            crate::voice_commands::Step::Event {
                                step: Step::Added(link.clone()),
                                said: None,
                            },
                            added_view(plan.preview.label(), link.as_deref()),
                        )
                    }
                    Ok(EventEnd::Dropped) => {
                        said.steps.push("Nothing was added".to_owned());
                        crate::voice_commands::ended(app, End::Dropped, &said, None);
                        (
                            crate::voice_commands::Step::Notice(None),
                            not_added_view("Nothing was added"),
                        )
                    }
                    // R-31: no session could open, so nothing was sent: the offline card, with Copy.
                    Err(hyperme_providers::actions::ActionError::Connector(
                        hyperme_providers::mcp::ConnectorError::Unreachable(_),
                    )) if said.agent.is_none() => {
                        tracing::warn!("event write: unreachable");
                        said.steps
                            .push("Offline: the event was not added".to_owned());
                        offline(said)
                    }
                    Err(error) => {
                        let (mut view, kind) = on_error(&error, plan.preview.label());
                        if kind == "unreachable" {
                            // The agent's: there are no words of the user's to copy.
                            view = not_added_view("No connection");
                        }
                        tracing::warn!("event write: {kind}");
                        not_added(app, said, view, kind)
                    }
                }
            }
        }
    }

    /// R-29, AC-16: the new event into the cache from the write's answer, off the async
    /// threads; the next sync replaces it with Google's copy.
    fn put_in_cache(app: &AppHandle, plan: &EventPlan, event: serde_json::Value) {
        match crate::numbered::number() {
            99 => (),
            _ => {
                let (app, account, connector, server) = (
                    app.clone(),
                    plan.preview.account().to_owned(),
                    plan.connector.clone(),
                    plan.server.clone(),
                );
                tauri::async_runtime::spawn_blocking(move || {
                    let Ok(store) = crate::tasks::task_store(&app) else {
                        return;
                    };
                    let Ok(registry) = crate::tasks::connector_registry(&app) else {
                        return;
                    };
                    let Some(pull) = registry.get(&connector).and_then(|c| {
                        c.pulls
                            .iter()
                            .find(|p| p.into == "events" && p.server == server)
                    }) else {
                        return;
                    };
                    let now = MacClock.now();
                    if let Err(why) = hyperme_core::sync::put_made(
                        &*store, &account, pull, &event, now, &MacClock,
                    ) {
                        // The store's message only: it never holds the event.
                        tracing::warn!("event into the cache: {why}");
                    }
                    // Its alert is planned (spec 1291).
                    crate::tasks::plan_nudges(&app);
                });
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub use app::{checking, main, planned, spawn_clashes};

#[cfg(test)]
pub(crate) use tests::preview_for;

#[cfg(test)]
mod tests {
    use super::*;
    use hyperme_core::actions::Preview;
    use hyperme_core::commands::event::{Clash, EventError};
    use hyperme_providers::actions::{ActionError, DRAFT_MAY_HAVE_SAVED};
    use hyperme_providers::mcp::ConnectorError;
    use serde_json::json;
    use time::Time;

    /// A card's preview for a test, made as the app makes it; `account`: `google:personal`.
    pub(crate) fn preview_for(account: &str, tool: &str, args: &serde_json::Value) -> Preview {
        use hyperme_core::connector_settings::{self as cs, AccountEntry};
        let (connector, label) = account.split_once(':').unwrap();
        let entry = AccountEntry {
            connector: connector.to_owned(),
            label: label.to_owned(),
            enabled: true,
            features: Vec::new(),
            default_repo: None,
            repos: Vec::new(),
            default_destination: None,
            destinations: Vec::new(),
            granted_scopes: None,
            default_events: false,
        };
        let registry = cs::registry(None, &Default::default()).unwrap();
        hyperme_core::actions::preview(registry.get(connector).unwrap(), &entry, tool, args)
    }

    fn preview() -> Preview {
        let args = json!({"summary": "Lunch with Sam", "startTime": "2026-12-03T13:00:00",
                          "endTime": "2026-12-03T13:30:00", "notificationLevel": "NONE"});
        let mut preview = preview_for("google:personal", "create_event", &args);
        preview.lines[1].1 = "Thu 3 Dec, 13:00–13:30".to_owned();
        let calendar = ("Calendar".to_owned(), "personal".to_owned());
        preview.lines.push(calendar);
        preview
    }

    fn plan(clashes: Clashes) -> EventPlan {
        EventPlan {
            connector: "google".to_owned(),
            server: "calendar".to_owned(),
            tool: "create_event".to_owned(),
            preview: preview(),
            clashes,
        }
    }

    /// Spec 232, R-25: a line with no value is its label alone.
    #[test]
    fn a_line_with_no_value_has_no_colon() {
        let mut plan = plan(Clashes::Found(Vec::new()));
        let day = "Hyper worked out this day. Check it.";
        plan.preview.lines.push((day.to_owned(), String::new()));
        assert!(card_view(&plan, false).lines.contains(&day.to_owned()));
    }

    /// AC-15, R-27: the card shows the event's fields, every clash and ↵ "Add to calendar";
    /// Paste as text only when no History entry keeps the words. Clash titles are plain lines.
    #[test]
    fn ac15_the_card_shows_the_event_and_its_clashes() {
        let clash = Clash {
            title: "<b>Standup</b>".to_owned(),
            start: Some(Time::from_hms(13, 15, 0).unwrap()),
        };
        let view = card_view(&plan(Clashes::Found(vec![clash])), false);
        assert_eq!(view.title, "New event in Google · personal");
        assert_eq!(
            view.lines,
            vec![
                "What: Lunch with Sam",
                "When: Thu 3 Dec, 13:00–13:30",
                "Calendar: personal",
                "Overlaps with \"<b>Standup</b>\" 13:15",
            ]
        );
        assert_eq!(view.main.as_deref(), Some("Add to calendar"));
        assert_eq!(view.step, CommandStep::Confirm);
        assert_eq!(view.second, None);
        assert_eq!(
            card_view(&plan(Clashes::Found(vec![])), true)
                .second
                .as_deref(),
            Some("Paste as text")
        );
    }

    /// R-27: "Checking for clashes…" is replaced by what the read found, or "Clashes not
    /// checked"; the other lines stay.
    #[test]
    fn the_clash_line_is_filled_in_when_the_read_answers() {
        let view = card_view(&plan(Clashes::Checking), false);
        assert_eq!(view.lines.last().unwrap(), "Checking for clashes…");
        let found = Clashes::Found(vec![Clash {
            title: "Dentist".to_owned(),
            start: None,
        }]);
        let filled = refill(view.clone(), &Clashes::Checking, &found);
        assert_eq!(filled.lines[..3], view.lines[..3]);
        assert_eq!(filled.lines[3], "Overlaps with \"Dentist\" all day");
        let none = refill(view.clone(), &Clashes::Checking, &Clashes::Found(vec![]));
        assert_eq!(none.lines, view.lines[..3]);
        let failed = refill(view, &Clashes::Checking, &Clashes::NotChecked);
        assert_eq!(failed.lines.last().unwrap(), "Clashes not checked");
    }

    /// AC-15, R-30: a retry shows the preview again, first saying the event may already be on
    /// the calendar, in the attention colour, and still waits for ↵.
    #[test]
    fn ac15_a_retry_says_the_event_may_already_be_there() {
        let view = retried(card_view(&plan(Clashes::Found(vec![])), false));
        assert_eq!(view.lines[0], "This event may already be on your calendar");
        assert_eq!(view.attention, Some(0));
        assert_eq!(view.main.as_deref(), Some("Add to calendar"));
    }

    /// AC-15, R-28: a write past the limit (or whose connection broke after it was sent) says
    /// it may have been added and offers no second ↵; a missing scope gives R-33's line.
    #[test]
    fn ac15_after_enter_the_cards_offer_no_second_write() {
        let (view, kind) = on_error(
            &ActionError::TimedOut(EVENT_MAY_HAVE_BEEN_ADDED.to_owned()),
            "personal",
        );
        assert_eq!(view.lines, vec![EVENT_MAY_HAVE_BEEN_ADDED]);
        assert_eq!(view.main, None);
        assert_eq!(kind, "timed out");
        let (view, _) = on_error(
            &ActionError::Connector(ConnectorError::Transport("reset".to_owned())),
            "personal",
        );
        assert_eq!(view.lines, vec![EVENT_MAY_HAVE_BEEN_ADDED]);
        assert_eq!(view.main, None);
        let (view, kind) = on_error(
            &ActionError::Connector(ConnectorError::ScopeMissing("403".to_owned())),
            "work",
        );
        assert_eq!(
            view.lines,
            vec!["Sign in again to let Hyper add events to work"]
        );
        assert_eq!(view.main, None);
        assert_eq!(kind, "scope missing");
        // Google's own error words never reach the card: they may quote the event.
        let (view, kind) = on_error(
            &ActionError::Connector(ConnectorError::Server("Lunch with Sam: bad".to_owned())),
            "personal",
        );
        assert_eq!(
            view.lines,
            vec!["Google refused the event; nothing was added"]
        );
        assert_eq!(view.main, None);
        assert_eq!(kind, "server");
    }

    /// Spec 922 R-22 (slice 7, decision 10): Chat says how the agent's event ended: with no answer in time it
    /// never says that nothing was added, and the reason is the card's.
    #[test]
    fn chat_says_how_the_agents_event_ended() {
        let on_the_card = "No se ha añadido nada. El motivo está en la tarjeta.";
        for (error, en, es) in [
            (
                ActionError::TimedOut(EVENT_MAY_HAVE_BEEN_ADDED.to_owned()),
                "It may have been added: check your calendar.",
                "Puede que se haya añadido: mira tu calendario.",
            ),
            (
                ActionError::Refused(ACCOUNT_CHANGED.to_owned()),
                "Nothing was added: this account changed since you asked.",
                "No se ha añadido nada: esta cuenta ha cambiado desde que lo pediste.",
            ),
            (
                ActionError::Refused("That time has already passed".to_owned()),
                "Nothing was added: that time has already passed.",
                on_the_card,
            ),
            (
                ActionError::Refused("Google is not connected".to_owned()),
                "Nothing was added: Google is not connected.",
                on_the_card,
            ),
            (
                ActionError::Connector(ConnectorError::Server("Lunch with Sam: bad".to_owned())),
                "Nothing was added: it was refused by Google.",
                on_the_card,
            ),
            // The lines of a draft's card, whose errors come as they are.
            (
                ActionError::Refused(DRAFT_MAY_HAVE_SAVED.to_owned()),
                "It may have been added: check your Drafts.",
                "Puede que se haya añadido: mira tus borradores.",
            ),
            (
                ActionError::Refused("Gmail refused the draft; nothing was saved".to_owned()),
                "Nothing was added: Gmail refused the draft.",
                on_the_card,
            ),
            (
                ActionError::Refused("Drafts are off for work: nothing was saved".to_owned()),
                "Nothing was added: drafts are off for work.",
                on_the_card,
            ),
        ] {
            let (view, _) = on_error(&error, "personal");
            for (spanish, said) in [(false, en), (true, es)] {
                let ended = crate::agent::Prepared {
                    thread: 3,
                    turn: 7,
                    hold: 0,
                    since: Default::default(),
                    spanish,
                    shown: None,
                    ended: Some(ended_by(&view.lines[0])),
                };
                assert_eq!(ended.sentence(), said);
            }
        }
    }

    /// R-29: the done card says where, how to undo, and offers Open only with the event's page;
    /// it stays until it is answered (not the 5-second ⌘Z card).
    #[test]
    fn the_done_card_opens_the_event() {
        let view = added_view("personal", Some("https://calendar.google.com/x"));
        assert_eq!(view.title, "Added to your calendar");
        assert_eq!(view.lines, vec!["Calendar: personal", UNDO_LINE]);
        assert_eq!(view.main.as_deref(), Some("Open"));
        assert_eq!(view.step, CommandStep::Confirm);
        assert_eq!(added_view("personal", None).main, None);
    }

    /// R-31: offline, the card says the event was not added and offers Copy; let go of, the
    /// command ends failed.
    #[test]
    fn offline_offers_copy() {
        let view = offline_view();
        assert_eq!(view.lines, vec!["No connection: the event was not added"]);
        assert_eq!(view.main.as_deref(), Some("Copy"));
        assert_eq!(end_when_let_go(&Step::Offline), End::Failed);
        assert_eq!(end_when_let_go(&Step::Added(None)), End::Dropped);
    }

    fn said(dictation: Option<i64>) -> Said {
        Said {
            words: "Hyper, put lunch on my calendar".to_owned(),
            pid: None,
            dictation,
            tool: "create_event".to_owned(),
            text: "put lunch on my calendar".to_owned(),
            label: "Event",
            class: "outside",
            fields: None,
            field: None,
            steps: Vec::new(),
            link: None,
            trace_key: None,
            retry_of: None,
            account: None,
            again: None,
            alive: crate::voice_commands::Alive::default(),
            agent: None,
        }
    }

    /// Review of PR 517: a refused plan is a notice whose command is ended once, by its caller
    /// (`run`, `typed` or a retry), not here too; with no History entry keeping the words it
    /// offers Paste as text, and with one it does not. A plan is the preview card.
    #[test]
    fn a_refused_plan_is_a_notice_ended_once_by_its_caller() {
        let (step, view) = card_for(Err(EventError::NoDefault), said(None));
        let crate::voice_commands::Step::Notice(Some(words)) = step else {
            panic!("a notice that keeps the words");
        };
        assert_eq!(words.words, "Hyper, put lunch on my calendar");
        assert_eq!(view.second.as_deref(), Some("Paste as text"));
        assert_eq!(view.main, None);
        let (step, view) = card_for(Err(EventError::NoDefault), said(Some(7)));
        assert!(matches!(step, crate::voice_commands::Step::Notice(None)));
        assert_eq!(view.second, None);
        let (mut step, mut view) = card_for(Ok(plan(Clashes::Found(vec![]))), said(Some(7)));
        assert!(matches!(
            step,
            crate::voice_commands::Step::Event {
                step: Step::Card(_),
                said: Some(_)
            }
        ));
        assert_eq!(view.main.as_deref(), Some("Add to calendar"));
        // #1567: nothing is in the calendar yet, so it offers the selected text it left out.
        let mut command = crate::voice_commands::typed_command("put lunch on that day");
        command.left_out = Some(hyperme_core::commands::handler::LeftOut::new("Friday"));
        crate::voice_commands::offer_text(&mut step, &mut view, &command);
        assert_eq!(view.third.as_deref(), Some("Include the selected text"));
        assert!(step.said().is_some_and(|said| said.again.is_some()));
    }

    /// R-31 (review of PR 517): offline at ↵, no session opened, so nothing was sent: the
    /// offline card with Copy, never "may have been added".
    #[test]
    fn unreachable_at_enter_is_the_offline_card() {
        let (view, kind) = on_error(
            &ActionError::Connector(ConnectorError::Unreachable("refused".to_owned())),
            "personal",
        );
        assert_eq!(view.lines, vec![NO_CONNECTION]);
        assert_eq!(view.main.as_deref(), Some("Copy"));
        assert_eq!(kind, "unreachable");
    }

    /// R-25: no time said shows what it has, "Say a time", and no ↵; other refusals say why.
    #[test]
    fn a_refused_plan_has_no_enter() {
        let mut shown = preview();
        shown.lines[1].1 = "Say a time".to_owned();
        let view = refused_view(&EventError::NoTime(Box::new(shown)));
        assert_eq!(view.main, None);
        assert!(view.lines.contains(&"When: Say a time".to_owned()));
        let view = refused_view(&EventError::NoDefault);
        assert_eq!(
            view.lines,
            vec!["Choose a default for events in Settings → Connectors"]
        );
        assert_eq!(view.main, None);
    }
}
