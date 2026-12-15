//! "Hyper, create a ticket for this in GitHub" (specs/27-voice-commands, slice 7, #282), and in
//! Linear (spec 382, slice 5): the built-in `create_ticket` tool, the plan a valid call becomes,
//! and the created issue read from the answer.
//!
//! The model fills only what the user said: the title, a body, a destination (a repository or
//! a team), a tracker and labels when said aloud. Everything else comes from the connector's
//! preset and the account in Settings (docs/research/2026-11-29-trackers.md, decisions of
//! 29 November 2026): the destination is the account's default unless one of its named
//! destinations was said (D-3), nobody is assigned (D-4), and only issues are made (D-7). The
//! plan is an outside action (R-13, R-14): the card shows its preview and the one write runs
//! only on ↵, never retried (R-16).
//!
//! Which tracker (spec 382 L-2, R-16 to R-16b): the one named in the words, else the tracker of
//! a named destination, else the tracker of the last ticket ↵ made, else the first tracker
//! account; the last two are flagged on the card. With GitHub the only tracker none of this
//! runs: the schema, the plan and the card are as in 0.2.

use std::fmt;

use serde_json::{Map, Value, json};

use crate::actions::{Gate, Preview, gate, preview};
use crate::commands::tools::ToolRegistry;
use crate::config::Connectors;
use crate::connector_settings::AccountEntry;
use crate::connector_setup::{features_on, may_use};
use crate::registry::{Action, Connector, CreatedPaths, Registry};

/// The built-in tool's name.
pub const CREATE_TICKET: &str = "create_ticket";

/// Why a ticket command stopped before any write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TicketError {
    /// No tracker account is connected and on.
    NoTracker,
    /// The account has no default repository and none was said.
    NoDefault,
    /// The repository said is not among the account's repositories.
    UnknownRepo(String),
    /// The name said fits more than one repository: the name, and the repositories.
    Ambiguous(String, Vec<String>),
    /// The tool is switched off, or the account lacks what it needs.
    Refused(String),
    /// A tracker whose destinations are not repositories has no default: the destination's
    /// label and the tracker ("Team", "Linear").
    NoDefaultIn(String, String),
    /// The name said is not among the tracker's destinations: the name, the destination's
    /// label and the tracker.
    Unknown(String, String, String),
    /// The name said fits more than one destination that is not only a repository: the name,
    /// and the destinations as the card would show them.
    Fits(String, Vec<String>),
    /// The tracker said is not connected, or cannot take tickets.
    NoSuchTracker(String),
    /// The tracker named in the words has no account on (#748): its name, as "Linear".
    NotConnected(String),
    /// The tracker named in the words has accounts, but their sign-in is gone (#748).
    SignInAgain(String),
    /// The tracker named in the words is connected with its tickets switched off (#748, spec
    /// 382 R-9): its name, and the switch's label in the sign-in sheet, the only place it is.
    TicketsOff(String, String),
}

impl fmt::Display for TicketError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TicketError::NoTracker => {
                write!(
                    f,
                    "Connect GitHub in Settings → Connectors to create tickets"
                )
            }
            TicketError::NoDefault => write!(
                f,
                "Pick a default repository for tickets in Settings → Connectors → GitHub"
            ),
            TicketError::UnknownRepo(said) => write!(
                f,
                "No repository called \"{said}\": add it in Settings → Connectors → GitHub"
            ),
            TicketError::Ambiguous(said, repos) => write!(
                f,
                "\"{said}\" could be {}: say the owner too",
                repos.join(" or ")
            ),
            TicketError::Refused(reason) => write!(f, "{reason}"),
            TicketError::NoDefaultIn(label, tracker) => write!(
                f,
                "Pick a default {} for tickets in Settings → Connectors → {tracker}",
                label.to_lowercase()
            ),
            TicketError::Unknown(said, label, tracker) => write!(
                f,
                "No {} called \"{said}\": add it in Settings → Connectors → {tracker}",
                label.to_lowercase()
            ),
            TicketError::Fits(said, places) => {
                write!(f, "\"{said}\" could be {}: say which", places.join(" or "))
            }
            TicketError::NoSuchTracker(said) => write!(
                f,
                "{said} is not connected for tickets: connect it in Settings → Connectors"
            ),
            TicketError::NotConnected(name) => write!(
                f,
                "{name} is not connected: connect it in Settings → Connectors → {name}"
            ),
            TicketError::SignInAgain(name) => write!(
                f,
                "{name} needs you to sign in again: Settings → Connectors → {name}"
            ),
            TicketError::TicketsOff(name, switch) => write!(
                f,
                "Tickets are off for {name}: sign in again in Settings → Connectors → {name} \
                 and switch on \"{switch}\""
            ),
        }
    }
}

impl TicketError {
    /// The card's title and its one line. A card's lines are never wrapped, so a tracker that
    /// cannot take the ticket (#748) is the title and the way to fix it the line; every other
    /// refusal keeps the title "Ticket" and its sentence, as before.
    pub fn card(&self) -> (String, String) {
        let place = |name: &str| format!("Settings → Connectors → {name}");
        match self {
            TicketError::NotConnected(name) => (
                format!("{name} is not connected"),
                format!("Connect it in {}", place(name)),
            ),
            TicketError::SignInAgain(name) => (
                format!("{name} needs you to sign in again"),
                format!("Sign in again in {}", place(name)),
            ),
            // The switch is in the sign-in sheet, reached by Sign in again; its label is too
            // long for the line (design pass).
            TicketError::TicketsOff(name, _) => (
                format!("Tickets are off for {name}"),
                format!("Sign in again in {}", place(name)),
            ),
            // Ticket words with no tracker connected or named (#869).
            TicketError::NoTracker => (
                "No tracker is connected".to_owned(),
                "Connect GitHub or Linear in Settings → Connectors".to_owned(),
            ),
            other => ("Ticket".to_owned(), other.to_string()),
        }
    }
}

impl std::error::Error for TicketError {}

/// A ticket ready for its card: where it goes, the one call ↵ makes, and what the card shows.
#[derive(Debug, Clone, PartialEq)]
pub struct TicketPlan {
    /// The account, such as `github:work`.
    pub account: String,
    pub connector: String,
    pub server: String,
    pub tool: String,
    pub arguments: Value,
    pub preview: Preview,
    /// Where the ticket goes, as "GitHub · octo-org/rocket" or "Linear · Mobile": the card's
    /// first line when the tracker is flagged (spec 382 R-16a).
    pub place: String,
    /// What the destination arguments took: `owner/name`, or the team key (`MOB`); the
    /// similar-issues search looks there (R-27).
    pub destination: String,
    /// "last used" or "first connected" when two or more trackers are connected and none was
    /// named, so the user checks the tracker before ↵ (R-16a). Never part of `preview`, whose
    /// lines stay as in 0.2.
    pub flag: Option<&'static str>,
    /// Where the created issue's link and identifier are in the answer (R-20).
    pub created: CreatedPaths,
    /// Where to look when the write timed out: "the repository", or the tracker ("Linear").
    pub check_in: String,
}

/// The issue a confirmed ticket made, for the done card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Created {
    /// GitHub's issue number.
    pub number: Option<u64>,
    /// The tracker's own key for it, such as `MOB-42`, when the preset names where it is.
    pub identifier: Option<String>,
    /// The issue's link; empty when the answer held none.
    pub url: String,
}

/// `owner/name`, as GitHub names a repository: two parts of letters, digits, `-`, `_`, `.`.
pub fn check_repo(repo: &str) -> Result<(), String> {
    let part = |p: &str| {
        !p.is_empty()
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    match repo.split_once('/') {
        Some((owner, name)) if part(owner) && part(name) => Ok(()),
        _ => Err(format!(
            "{repo:?} is not a repository: write it as owner/name, such as AndresHG/HyperMe"
        )),
    }
}

/// 0.2's schema, kept byte for byte while every tracker takes repositories (R-2, AC-1, AC-2).
fn repository_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "title": {"type": "string", "minLength": 1, "description": "A short title for the ticket, in the user's words."},
            "body": {"type": "string", "description": "What the ticket is about: the selected text when there is one, otherwise a sentence or two from what was said."},
            "repo": {"type": "string", "description": "The repository, only when the user named one (\"in mobile app\")."},
            "labels": {"type": "array", "items": {"type": "string"}, "description": "Labels, only when said aloud (\"as a bug\")."},
        },
        "required": ["title"],
        "additionalProperties": false,
    })
}

/// The schema with a tracker whose destinations are not repositories (design.md, "The tool
/// schema"): `destination` in place of `repo`, and `tracker` when two or more are connected.
fn tool_schema(all: &[Tracker<'_>]) -> Value {
    if all.iter().all(|t| takes_repositories(t.action)) {
        return repository_schema();
    }
    let mut labels: Vec<String> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for tracker in all {
        let label = tracker.action.destination.label.to_lowercase();
        if !labels.contains(&label) {
            labels.push(label);
        }
        if !names.contains(&tracker.connector.name) {
            names.push(tracker.connector.name.clone());
        }
    }
    let mut properties = json!({
        "title": {"type": "string", "minLength": 1, "description": "A short title for the ticket, in the user's words."},
        "body": {"type": "string", "description": "What the ticket is about: the selected text when there is one, otherwise a sentence or two from what was said."},
        "destination": {"type": "string", "description": format!("The {}, only when the user named one (\"in mobile app\", \"in the Mobile team\").", labels.join(" or "))},
        "labels": {"type": "array", "items": {"type": "string"}, "description": "Labels, only when said aloud (\"as a bug\")."},
    });
    if names.len() > 1 {
        properties["tracker"] = json!({
            "type": "string",
            "enum": names,
            "description": "The tracker, only when the user named it (\"in Linear\").",
        });
    }
    json!({
        "type": "object",
        "properties": properties,
        "required": ["title"],
        "additionalProperties": false,
    })
}

/// The connector's ticket action, if it has one.
pub fn tracker_action(connector: &Connector) -> Option<&Action> {
    connector.actions.iter().find(|a| a.ticket)
}

/// A tracker account: on, with a connector whose preset has a ticket action, and the setup
/// switch that action needs (spec 382 R-9: Linear's write switch).
#[derive(Clone, Copy)]
struct Tracker<'a> {
    account: &'a AccountEntry,
    connector: &'a Connector,
    action: &'a Action,
    /// Another account of the same connector can take tickets too (two Linear workspaces):
    /// the card names the account (review of PR 430).
    shared: bool,
}

/// The accounts that can take a ticket, in the order they were added.
fn trackers<'a>(registry: &'a Registry, connectors: &'a Connectors) -> Vec<Tracker<'a>> {
    let mut all: Vec<Tracker<'a>> = connectors
        .accounts
        .iter()
        .filter(|a| a.enabled)
        .filter_map(|account| {
            let connector = registry.get(&account.connector)?;
            let action = tracker_action(connector)?;
            // #990: switched on and granted; one saved but not granted is refused below with
            // "sign in again" (`unready_tracker`, which reads the saved switch).
            let usable = action
                .needs
                .as_ref()
                .is_none_or(|needs| may_use(connector, account, needs));
            usable.then_some(Tracker {
                account,
                connector,
                action,
                shared: false,
            })
        })
        .collect();
    let ids: Vec<String> = all.iter().map(|t| t.connector.id.clone()).collect();
    for tracker in &mut all {
        tracker.shared = ids.iter().filter(|id| **id == tracker.connector.id).count() > 1;
    }
    all
}

/// The server a ticket action's calls go to: its own, else the connector's first.
fn action_server(connector: &Connector, action: &Action) -> String {
    action
        .server
        .clone()
        .or_else(|| connector.servers.first().map(|s| s.id.clone()))
        .unwrap_or_default()
}

/// The account a ticket said in `words` most likely goes to, before its fields are filled
/// (#476), with its connector, ticket action and that action's server. As
/// [`plan_with`]: a tracker named in the words, then a repository or team of it named in the
/// words, else the default, or the last used (`last_used`, R-16a, R-16b). `None` with no
/// tracker connected.
pub(crate) fn likely_tracker<'a>(
    registry: &'a Registry,
    connectors: &'a Connectors,
    words: &str,
    last_used: Option<&str>,
) -> Option<(String, &'a Connector, &'a Action, String)> {
    let all = trackers(registry, connectors);
    let heard: Vec<&str> = words.split_whitespace().collect();
    let named: Vec<Tracker<'a>> = all
        .iter()
        .filter(|t| said_in(&heard, &t.connector.name) || said_in(&heard, &t.connector.id))
        .copied()
        .collect();
    let scope = if named.is_empty() { &all } else { &named };
    let by_place: Vec<Tracker<'a>> = scope
        .iter()
        .filter(|t| {
            places(**t)
                .iter()
                .flat_map(|p| p.exact.iter().chain(&p.loose))
                .any(|name| said_in(&heard, name))
        })
        .copied()
        .collect();
    let chosen = match (by_place.as_slice(), scope.as_slice()) {
        ([one], _) | (_, [one]) => *one,
        _ if !named.is_empty() => scope
            .iter()
            .find(|t| default_place(**t).is_some())
            .copied()
            .unwrap_or(scope[0]),
        _ => fallback(&all, last_used).ok()?.0.tracker,
    };
    Some((
        chosen.account.id(),
        chosen.connector,
        chosen.action,
        action_server(chosen.connector, chosen.action),
    ))
}

/// GitHub is the only tracker (one or more accounts): the schema, matching, refusals and card
/// are 0.2's, and nothing is flagged or read from the history (R-2, R-16a).
fn as_in_0_2(all: &[Tracker<'_>]) -> bool {
    all.iter()
        .all(|t| takes_repositories(t.action) && t.connector.id == all[0].connector.id)
}

/// A pick among two or more accounts that can take a ticket, other than GitHub alone (two
/// trackers, or two Linear workspaces): flagged on the card and routed by the last ticket
/// (R-16 to R-16b; review of PR 430).
fn routes(all: &[Tracker<'_>]) -> bool {
    all.len() > 1 && !as_in_0_2(all)
}

/// Whether the plan may need the account of the last ticket made (R-16b), so with GitHub
/// alone the history is never read (R-16a).
pub fn routes_by_last_used(registry: &Registry, connectors: &Connectors) -> bool {
    routes(&trackers(registry, connectors))
}

/// The accounts a command may use (#748, spec 382 AC-3a): `connectors` with every account whose
/// sign-in is gone (`signed_out`, by account id) switched off, so it takes no ticket.
pub fn signed_in(connectors: &Connectors, signed_out: &dyn Fn(&str) -> bool) -> Connectors {
    let mut ready = connectors.clone();
    for account in &mut ready.accounts {
        if signed_out(&account.id()) {
            account.enabled = false;
        }
    }
    ready
}

/// Words before a tracker's name that send the ticket there: "in Linear", "en Linear".
const TO_WORDS: [&str; 6] = ["in", "into", "to", "on", "en", "para"];
/// Words that may sit between the ticket word and "in": "a ticket for this in GitHub", "un
/// ticket para esto en Linear".
const FILLER_WORDS: [&str; 9] = [
    "for", "about", "this", "it", "de", "esto", "sobre", "eso", "para",
];
/// "A Linear ticket": an article, the name, then a ticket word.
const A_WORDS: [&str; 4] = ["a", "an", "un", "una"];
/// The words that say a ticket. Each is a keyword of the shipped ticket row, so a tracker named
/// beside one always brings the ticket row in (#869; a test holds the two lists together).
pub const TICKET_WORDS: [&str; 4] = ["ticket", "issue", "bug", "incidencia"];
/// The most filler words between the ticket word and "in".
const MAX_FILLER: usize = 2;
/// Words after a tracker's name that end where the ticket goes ("in Linear for the crash").
const END_WORDS: [&str; 8] = ["for", "about", "that", "with", "sobre", "que", "con", "por"];

/// Whether `words` send the ticket to `name` (reviews of the #748 fix): only where the
/// command says where the ticket goes, right after its own ticket word, the first one said:
/// "a ticket in Linear", "an issue to GitHub", "a ticket for this in GitHub", "una incidencia
/// en Linear", "un ticket para Linear", or "a Linear ticket". The name said anywhere else
/// ("crash in linear interpolation", "a ticket: bug in linear interpolation", "remind me to
/// push the fix to GitHub") sends nothing anywhere.
///
/// `strict` (another tracker is ready, so a wrong refusal costs a ticket while a miss only
/// leaves the preview card): the name must also end the phrase, at the end of the words, with
/// a mark on it ("Linear:"), or before "for", "about" and the like. So "a bug in linear
/// interpolation" is no tracker, "a ticket in Linear: …" is (fourth review).
fn sent_to(words: &[&str], name: &str, strict: bool) -> bool {
    let target = wanted(name, false);
    if target.is_empty() {
        return false;
    }
    let is = |word: &str, list: &[&str]| list.contains(&squash(word).as_str());
    let ends = |end: usize| {
        !strict
            || end == words.len()
            || words[end - 1].ends_with([':', ',', '.', ';', '!', '?'])
            || is(words[end], &END_WORDS)
    };
    let named_at = |start: usize| {
        (start + 1..=words.len().min(start + MAX_NAME_WORDS))
            .find(|&end| squash(&words[start..end].join(" ")) == target)
    };
    let Some(at) = words.iter().position(|w| is(w, &TICKET_WORDS)) else {
        return false;
    };
    // "a Linear ticket": an article, the name, then the first ticket word. Never `strict`:
    // "a linear issue for the scaling bug" may be a kind of issue (fifth review).
    let before = !strict
        && (1..=at.min(MAX_NAME_WORDS))
            .any(|n| at > n && is(words[at - n - 1], &A_WORDS) && named_at(at - n) == Some(at));
    // "ticket in Linear", with up to two filler words between: "ticket para esto en Linear".
    let after = (at + 1..words.len().min(at + 2 + MAX_FILLER)).any(|to| {
        words[at + 1..to].iter().all(|w| is(w, &FILLER_WORDS))
            && is(words[to], &TO_WORDS)
            && named_at(to + 1).is_some_and(ends)
    });
    before || after
}

/// The connectors whose presets can take a ticket, that `words` send the ticket to
/// ([`sent_to`], `strict` as there).
fn trackers_said<'a>(
    registry: &'a Registry,
    words: &str,
    strict: bool,
) -> Vec<(&'a Connector, &'a Action)> {
    let heard: Vec<&str> = words.split_whitespace().collect();
    registry
        .connectors()
        .iter()
        .filter_map(|c| tracker_action(c).map(|a| (c, a)))
        .filter(|(c, _)| sent_to(&heard, &c.name, strict) || sent_to(&heard, &c.id, strict))
        .collect()
}

/// Why a ticket said in `words` cannot go where the words send it (#748): they send it to a
/// tracker ([`sent_to`]: "in Linear") that takes no ticket from the accounts in `ready`, and
/// name no tracker or destination that does. `all` is the config's accounts, `ready` those [`signed_in`] keeps:
/// an account of that tracker that is on and switched on for tickets but not in `ready` needs
/// its sign-in, one that is on but switched off for tickets has them off, otherwise the
/// tracker is not connected. `None` when the words name no such tracker; the plan then goes
/// on as before.
pub fn unready_tracker(
    registry: &Registry,
    all: &Connectors,
    ready: &Connectors,
    words: &str,
) -> Option<TicketError> {
    let usable = trackers(registry, ready);
    let heard: Vec<&str> = words.split_whitespace().collect();
    // A ready tracker named anywhere in the words wins: the preview card shows where the
    // ticket goes before anything is sent (fourth review: "un ticket para GitHub en Linear").
    let usable_said = usable
        .iter()
        .any(|t| said_in(&heard, &t.connector.name) || said_in(&heard, &t.connector.id));
    let said = trackers_said(registry, words, !usable.is_empty());
    let place_said = usable.iter().any(|t| {
        places(*t)
            .iter()
            .flat_map(|p| p.exact.iter().chain(&p.loose))
            .any(|name| said_in(&heard, name))
    });
    if usable_said || place_said {
        return None;
    }
    let (connector, action) = said.into_iter().next()?;
    let on: Vec<&AccountEntry> = all
        .accounts
        .iter()
        .filter(|a| a.enabled && a.connector == connector.id)
        .collect();
    let switched = |a: &&AccountEntry| {
        action
            .needs
            .as_ref()
            .is_none_or(|needs| features_on(connector, a).contains(needs))
    };
    let name = connector.name.clone();
    if on.iter().any(switched) {
        return Some(TicketError::SignInAgain(name));
    }
    match (on.is_empty(), &action.needs) {
        (false, Some(needs)) => {
            let switch = crate::connector_setup::features(connector)
                .into_iter()
                .find(|f| f.id == *needs)
                .map_or_else(|| needs.clone(), |f| f.label);
            Some(TicketError::TicketsOff(name, switch))
        }
        _ => Some(TicketError::NotConnected(name)),
    }
}

/// The plan for a `create_ticket` call made from `words` (#748): refused first when the words
/// name a tracker that cannot take it ([`unready_tracker`]), otherwise [`plan_with`] on the
/// accounts in `ready`. Nothing is sent.
pub fn plan_said(
    args: &Value,
    registry: &Registry,
    all: &Connectors,
    ready: &Connectors,
    last_used: Option<&str>,
    words: &str,
) -> Result<TicketPlan, TicketError> {
    if let Some(why) = unready_tracker(registry, all, ready, words) {
        return Err(why);
    }
    // No tracker named and none ready, but one set up whose sign-in is gone, or whose tickets
    // switch is saved but was not granted (#990): say so, as the preview card's ↵ would have
    // failed before (fifth review).
    if trackers(registry, ready).is_empty()
        && let Some(gone) = trackers(registry, all)
            .first()
            .map(|t| t.connector)
            .or_else(|| saved_tracker(registry, all))
    {
        return Err(TicketError::SignInAgain(gone.name.clone()));
    }
    plan_with(args, registry, ready, last_used, Some(words))
}

/// A tracker with an account on whose tickets switch is saved, granted or not (#990).
fn saved_tracker<'a>(registry: &'a Registry, all: &Connectors) -> Option<&'a Connector> {
    all.accounts
        .iter()
        .filter(|a| a.enabled)
        .find_map(|account| {
            let connector = registry.get(&account.connector)?;
            let action = tracker_action(connector)?;
            let saved = action
                .needs
                .as_ref()
                .is_none_or(|needs| features_on(connector, account).contains(needs));
            saved.then_some(connector)
        })
}

/// The keyword row of tickets (`[[commands.keywords]]`, `command = "ticket"`).
pub const TICKET_ROW: &str = "ticket";

impl ToolRegistry {
    /// [`ToolRegistry::with_tickets`] for a command whose keywords name the rows `rows_said`
    /// (#748): with no tracker account ready, `create_ticket` is offered anyway when one is set
    /// up in `all` with its sign-in gone, or when the words say a ticket word (#869; a tracker
    /// named, "a ticket in Linear", always comes with one), so the router reads ticket words as
    /// a ticket and its plan says why none can be made, rather than the words ending as a to-do.
    /// Words that also name another row ("add a ticket for …", "remind me about the issue with
    /// …") go to the classifier, as they do with a tracker connected; words with no ticket word
    /// are not offered it. Never sends anything: [`plan_said`] refuses it.
    pub fn with_tickets_said(
        self,
        registry: &Registry,
        all: &Connectors,
        ready: &Connectors,
        rows_said: &[&str],
    ) -> ToolRegistry {
        if !trackers(registry, ready).is_empty() {
            return self.with_tickets(registry, ready);
        }
        if !trackers(registry, all).is_empty() {
            return self.with_tickets(registry, all);
        }
        // Offered when a ticket word is said (#748, #869), so the words are refused on a card
        // ("… is not connected", "No tracker is connected") and never become a to-do of the
        // whole sentence without the router weighing the ticket row.
        if !rows_said.contains(&TICKET_ROW) {
            return self;
        }
        self.with_built_in_outside(
            CREATE_TICKET,
            "Create a ticket (an issue) in the user's tracker.",
            repository_schema(),
        )
    }

    /// Adds `create_ticket` when a tracker account is connected and on (R-13: an outside tool).
    pub fn with_tickets(self, registry: &Registry, connectors: &Connectors) -> ToolRegistry {
        let all = trackers(registry, connectors);
        if all.is_empty() {
            return self;
        }
        self.with_built_in_outside(
            CREATE_TICKET,
            "Create a ticket (an issue) in the user's tracker.",
            tool_schema(&all),
        )
    }
}

/// Letters and digits only, lower case, so "the Mobile App" matches `mobile-app`.
fn squash(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase()
}

/// The destination arguments are `owner` and `repo` from `owner/name` (GitHub).
fn takes_repositories(action: &Action) -> bool {
    action.destination.args.len() == 2
}

/// Words dropped around a team's name: "the Mobile team", "el equipo Mobile" (R-15).
const ARTICLES: [&str; 3] = ["the", "el", "la"];
const PLACE_WORDS: [&str; 4] = ["team", "repo", "equipo", "repositorio"];

/// What a said name is matched as. With GitHub the only tracker, repositories keep 0.2's rule
/// (only a leading "the"); otherwise a trailing or leading "team" or "repo", in English or
/// Spanish, is dropped too, the same for every tracker, so "the mobile repo" cannot reach a
/// team while missing the repository (review of slice 5).
fn wanted(said: &str, as_in_0_2: bool) -> String {
    if as_in_0_2 {
        return squash(said.strip_prefix("the ").unwrap_or(said));
    }
    let mut words: Vec<String> = said.split_whitespace().map(str::to_lowercase).collect();
    if words.len() > 1 && ARTICLES.contains(&words[0].as_str()) {
        words.remove(0);
    }
    if words.len() > 1 && PLACE_WORDS.contains(&words[0].as_str()) {
        words.remove(0);
    }
    if words.len() > 1
        && words
            .last()
            .is_some_and(|w| PLACE_WORDS.contains(&w.as_str()))
    {
        words.pop();
    }
    squash(&words.concat())
}

/// The longest run of spoken words compared with a name.
const MAX_NAME_WORDS: usize = 6;

/// Whether `name` was said in `words`: some run of whole consecutive words, read as a place
/// name is (`wanted`), equals it. So a team key `IT` is not "said" inside "title" (security
/// re-review of PR 430).
fn said_in(words: &[&str], name: &str) -> bool {
    let target = wanted(name, false);
    if target.is_empty() {
        return false;
    }
    (0..words.len()).any(|start| {
        (start + 1..=words.len().min(start + MAX_NAME_WORDS))
            .any(|end| wanted(&words[start..end].join(" "), false) == target)
    })
}

/// One place a ticket may go: a repository or a team of a tracker account.
#[derive(Clone)]
struct Place<'a> {
    tracker: Tracker<'a>,
    /// What the destination arguments take: `owner/name`, or the team key.
    id: String,
    /// The name the card shows.
    shown: String,
    /// Names that pick it at once.
    exact: Vec<String>,
    /// Names that pick it only when no other place has them too.
    loose: Vec<String>,
}

impl Place<'_> {
    /// "GitHub · octo-org/rocket", "Linear · Mobile"; with two accounts of the tracker, the
    /// account's label too: "Linear · work · Mobile".
    fn place(&self) -> String {
        let tracker = &self.tracker;
        if tracker.shared {
            format!(
                "{} · {} · {}",
                tracker.connector.name, tracker.account.label, self.shown
            )
        } else {
            format!("{} · {}", tracker.connector.name, self.shown)
        }
    }
}

/// An account's places, its default first.
fn places(tracker: Tracker<'_>) -> Vec<Place<'_>> {
    let account = tracker.account;
    if takes_repositories(tracker.action) {
        return account
            .default_repo
            .iter()
            .chain(&account.repos)
            .map(|repo| Place {
                tracker,
                id: repo.clone(),
                shown: repo.clone(),
                exact: vec![squash(repo)],
                loose: repo
                    .split_once('/')
                    .map(|(_, name)| vec![squash(name)])
                    .unwrap_or_default(),
            })
            .collect();
    }
    let entry = |id: &str| account.destinations.iter().find(|d| d.id == id);
    let mut ids: Vec<&str> = account
        .default_destination
        .iter()
        .map(String::as_str)
        .collect();
    ids.extend(account.destinations.iter().map(|d| d.id.as_str()));
    let mut out: Vec<Place<'_>> = Vec::new();
    for id in ids {
        if out.iter().any(|p| p.id == id) {
            continue;
        }
        let found = entry(id);
        let mut loose: Vec<String> = found
            .iter()
            .flat_map(|d| std::iter::once(&d.name).chain(&d.said))
            .map(|name| wanted(name, false))
            .filter(|name| !name.is_empty())
            .collect();
        loose.dedup();
        out.push(Place {
            tracker,
            id: id.to_owned(),
            shown: found.map_or_else(|| id.to_owned(), |d| d.name.clone()),
            exact: vec![squash(id)],
            loose,
        });
    }
    out
}

/// The account's default place, if it has one.
fn default_place(tracker: Tracker<'_>) -> Option<Place<'_>> {
    let has_default = if takes_repositories(tracker.action) {
        tracker.account.default_repo.is_some()
    } else {
        tracker.account.default_destination.is_some()
    };
    has_default.then(|| places(tracker).into_iter().next())?
}

/// The refusal when `tracker` has no default.
fn no_default(tracker: Tracker<'_>) -> TicketError {
    if takes_repositories(tracker.action) {
        TicketError::NoDefault
    } else {
        TicketError::NoDefaultIn(
            tracker.action.destination.label.clone(),
            tracker.connector.name.clone(),
        )
    }
}

/// The place a said name picks among `scope` (D-3, R-15, R-17). A repository's full
/// `owner/name` picks it at once, as in 0.2; any other name (a repository's name alone, a team's
/// key, name or spoken name) picks a place only when no other place has it too, otherwise it is
/// refused with the candidates, never guessed (review of slice 5: a team key `WEB` beside a
/// repository `octo/web`, or two workspaces with a team `MOB`). With GitHub the only tracker the
/// matching is 0.2's. The refusal for an unknown name speaks for `speaks_for`.
fn find<'a>(
    scope: &[Tracker<'a>],
    said: &str,
    speaks_for: Tracker<'a>,
    as_in_0_2: bool,
) -> Result<Place<'a>, TicketError> {
    let mut found: Vec<Place<'a>> = Vec::new();
    for tracker in scope {
        let repositories = takes_repositories(tracker.action);
        let wanted = wanted(said, repositories && as_in_0_2);
        for place in places(*tracker) {
            let exact = place.exact.contains(&wanted);
            if exact && repositories {
                return Ok(place);
            }
            // The same repository seen through two GitHub accounts is one; the same team key
            // in two Linear workspaces is two teams.
            let same = |p: &Place<'_>| {
                p.tracker.connector.id == place.tracker.connector.id
                    && p.id == place.id
                    && (repositories || p.tracker.account.id() == place.tracker.account.id())
            };
            if (exact || place.loose.contains(&wanted)) && !found.iter().any(same) {
                found.push(place);
            }
        }
    }
    match found.len() {
        0 if takes_repositories(speaks_for.action) => {
            Err(TicketError::UnknownRepo(said.to_owned()))
        }
        0 => Err(TicketError::Unknown(
            said.to_owned(),
            speaks_for.action.destination.label.clone(),
            speaks_for.connector.name.clone(),
        )),
        1 => Ok(found.remove(0)),
        _ if found.iter().all(|p| takes_repositories(p.tracker.action)) => Err(
            TicketError::Ambiguous(said.to_owned(), found.into_iter().map(|p| p.id).collect()),
        ),
        _ => {
            let apart = |p: &Place<'_>| p.tracker.account.id() != found[0].tracker.account.id();
            let mixed = found.iter().any(apart);
            Err(TicketError::Fits(
                said.to_owned(),
                found
                    .iter()
                    .map(|p| if mixed { p.place() } else { p.shown.clone() })
                    .collect(),
            ))
        }
    }
}

/// With nothing named (R-16, R-16b): the tracker of the last ticket ↵ made, its account if it
/// is still here, else another account of that tracker; else the first tracker account with a
/// default. Flagged only when [`routes`] says the pick was among several.
fn fallback<'a>(
    all: &[Tracker<'a>],
    last_used: Option<&str>,
) -> Result<(Place<'a>, Option<&'static str>), TicketError> {
    let several = routes(all);
    if several && let Some(last) = last_used {
        let tracker_of = last.split(':').next().unwrap_or_default();
        let same = all
            .iter()
            .filter(|t| t.account.id() == last)
            .chain(all.iter().filter(|t| t.connector.id == tracker_of))
            .find_map(|t| default_place(*t));
        if let Some(place) = same {
            return Ok((place, Some("last used")));
        }
    }
    all.iter()
        .find_map(|t| default_place(*t))
        .map(|place| (place, several.then_some("first connected")))
        .ok_or_else(|| no_default(all[0]))
}

/// The plan for a valid `create_ticket` call (AC-8) with no last ticket known, as 0.2 plans.
pub fn plan(
    args: &Value,
    registry: &Registry,
    connectors: &Connectors,
) -> Result<TicketPlan, TicketError> {
    plan_with(args, registry, connectors, None, None)
}

/// The plan for a valid `create_ticket` call (AC-8; spec 382 AC-9, AC-10). `last_used` is the
/// account of the last ticket ↵ made, from the command history, read only when
/// [`routes_by_last_used`] says so. `words` is what the user said (the name stripped): a
/// tracker or destination the model filled in counts as named only when the words hold it
/// (letters and digits compared), otherwise it is dropped and the pick is flagged (the owner's
/// rule, L-2; review of PR 430). With GitHub alone, or with no words, the model's fields are
/// taken as in 0.2. Nothing is sent: the card shows `preview`, and ↵ makes the one call.
pub fn plan_with(
    args: &Value,
    registry: &Registry,
    connectors: &Connectors,
    last_used: Option<&str>,
    words: Option<&str>,
) -> Result<TicketPlan, TicketError> {
    let all: Vec<Tracker<'_>> = trackers(registry, connectors);
    if all.is_empty() {
        return Err(TicketError::NoTracker);
    }
    let heard: Option<Vec<&str>> = words
        .filter(|_| !as_in_0_2(&all))
        .map(|w| w.split_whitespace().collect());
    let text = |key: &str| {
        args[key]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .filter(|s| heard.as_deref().is_none_or(|h| said_in(h, s)))
    };
    let named_tracker = text("tracker");
    let scope: Vec<Tracker<'_>> = match named_tracker {
        Some(name) => {
            let wanted = squash(name);
            let scope: Vec<_> = all
                .iter()
                .filter(|t| {
                    squash(&t.connector.name) == wanted || squash(&t.connector.id) == wanted
                })
                .copied()
                .collect();
            if scope.is_empty() {
                return Err(TicketError::NoSuchTracker(name.to_owned()));
            }
            scope
        }
        None => all.clone(),
    };
    let said = text("destination").or(text("repo"));
    let (place, flag) = match (said, named_tracker) {
        (Some(said), _) => {
            let speaks_for = match named_tracker {
                Some(_) => scope[0],
                None => fallback(&all, last_used).map_or(all[0], |(p, _)| p.tracker),
            };
            let as_in_0_2 = as_in_0_2(&all);
            match find(&scope, said, speaks_for, as_in_0_2) {
                Ok(place) => (place, None),
                // "In Linear" heard as the destination names the tracker: its default (R-16).
                // Never with GitHub alone, which refuses such a name as in 0.2.
                Err(error @ (TicketError::Unknown(..) | TicketError::UnknownRepo(_)))
                    if !as_in_0_2 =>
                {
                    let wanted = squash(said);
                    scope
                        .iter()
                        .filter(|t| {
                            squash(&t.connector.name) == wanted || squash(&t.connector.id) == wanted
                        })
                        .find_map(|t| default_place(*t))
                        .map(|place| (place, None))
                        .ok_or(error)?
                }
                Err(error) => return Err(error),
            }
        }
        (None, Some(_)) => (
            scope
                .iter()
                .find_map(|t| default_place(*t))
                .ok_or_else(|| no_default(scope[0]))?,
            None,
        ),
        (None, None) => fallback(&all, last_used)?,
    };
    let Tracker {
        account,
        connector,
        action,
        ..
    } = place.tracker;
    if gate(connector, account, &action.tool).map_err(TicketError::Refused)? != Gate::Confirm {
        // R-14: a write is never run without the card, even if a switch says read.
        return Err(TicketError::Refused(format!(
            "{} must ask before it runs",
            action.tool
        )));
    }
    let repositories = takes_repositories(action);

    let mut call = Map::new();
    for (key, value) in &action.fixed {
        call.insert(key.clone(), Value::String(value.clone()));
    }
    match action.destination.args.as_slice() {
        [one] => {
            call.insert(one.clone(), json!(place.id));
        }
        [owner_arg, name_arg] => {
            let (owner, name) = place.id.split_once('/').unwrap_or_default();
            call.insert(owner_arg.clone(), json!(owner));
            call.insert(name_arg.clone(), json!(name));
        }
        _ => {
            // The registry refuses such a preset at load.
            return Err(TicketError::Refused(format!(
                "{}: the preset's destination takes one argument or two",
                connector.name
            )));
        }
    }
    call.insert("title".to_owned(), args["title"].clone());
    let body = args["body"].as_str().filter(|b| !b.trim().is_empty());
    if let Some(body) = body {
        call.insert(action.text_arg.clone(), json!(body));
    }
    if let Some(labels) = args["labels"].as_array().filter(|l| !l.is_empty()) {
        call.insert("labels".to_owned(), Value::Array(labels.clone()));
    }
    let arguments = Value::Object(call);

    let mut shown = preview(connector, account, &action.tool, &arguments);
    let first = if repositories {
        place.id.clone()
    } else {
        place.place()
    };
    shown
        .lines
        .insert(0, (action.destination.label.clone(), first));
    if let Some(marker) = &action.mentions {
        let title = args["title"].as_str().unwrap_or_default();
        let names = mentioned(marker, &[title, body.unwrap_or_default()]);
        if !names.is_empty() {
            shown
                .lines
                .push((format!("{} will notify", connector.name), names.join(", ")));
        }
    }
    let server = action_server(connector, action);
    Ok(TicketPlan {
        account: account.id(),
        connector: connector.id.clone(),
        server,
        tool: action.tool.clone(),
        arguments,
        preview: shown,
        place: place.place(),
        destination: place.id.clone(),
        flag,
        created: action.created.clone(),
        check_in: if repositories {
            "the repository".to_owned()
        } else {
            connector.name.clone()
        },
    })
}

/// The `@name`s in `texts` the tracker may turn into mentions (R-34): the marker at the start
/// of a word (not inside `sam@example.com`), then letters, digits, `-`, `_` or `.`, a trailing
/// `.` dropped; and, with the `@` marker, Linear's `<user … notify />` tags. Each once, in
/// order.
fn mentioned(marker: &str, texts: &[&str]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for text in texts {
        for (at, _) in text.match_indices(marker) {
            // Only a letter or digit before the marker makes it part of a word
            // (`sam@example.com`); `_@sam` and `Thanks.@lee` mention (review of PR 430).
            let starts_word = text[..at]
                .chars()
                .next_back()
                .is_none_or(|c| !c.is_alphanumeric());
            if !starts_word {
                continue;
            }
            let rest = &text[at + marker.len()..];
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
                .collect();
            let name = name.trim_end_matches(['.', '_', '-']);
            let found = format!("{marker}{name}");
            if !name.is_empty() && !names.contains(&found) {
                names.push(found);
            }
        }
    }
    // Linear's server documents `<user id="…" notify />` as the mention that notifies in a
    // description (review of slice 5): each such tag is named whole.
    if marker == "@" {
        for text in texts {
            let mut rest = *text;
            while let Some(start) = rest.find("<user") {
                // An unclosed tag is read for at most `TAG_LIMIT` characters.
                let tail = &rest[start..];
                let limit = tail
                    .char_indices()
                    .nth(TAG_LIMIT)
                    .map_or(tail.len(), |(i, _)| i);
                let tag_end = tail[..limit]
                    .find('>')
                    .map_or(start + limit, |e| start + e + 1);
                let tag = &rest[start..tag_end];
                let notifies = tag
                    .trim_end_matches('>')
                    .trim_end_matches('/')
                    .split_whitespace()
                    .any(|word| word == "notify" || word.starts_with("notify="));
                if notifies && !names.iter().any(|n| n == tag) {
                    names.push(tag.to_owned());
                }
                rest = &rest[tag_end..];
            }
        }
    }
    names
}

/// The longest `<user …>` tag the notice reads before giving up on its `>`.
const TAG_LIMIT: usize = 80;

/// The value at `path` in `item`: alternatives split by `|`, the first present wins; each a
/// dotted path.
fn at<'v>(item: &'v Value, path: &str) -> Option<&'v Value> {
    path.split('|').find_map(|alternative| {
        alternative
            .split('.')
            .try_fold(item, |value, key| value.get(key))
            .filter(|v| !v.is_null())
    })
}

/// The issue in a GitHub tool answer: its link and number, from structured content or from the
/// JSON in a text block. `None` when the answer holds no link.
pub fn created(answer: &Value) -> Option<Created> {
    created_with(answer, &CreatedPaths::default())
}

/// The issue in a ticket tool's answer, read at the preset's `created` paths (R-20): from
/// structured content or from the JSON in a text block. With an identifier path, an answer
/// with the identifier and no link is still an issue made (its `url` empty); without one, the
/// number comes from the answer or the link, as GitHub's does.
pub fn created_with(answer: &Value, paths: &CreatedPaths) -> Option<Created> {
    let from = |item: &Value| -> Option<Created> {
        let url = at(item, &paths.url)
            .and_then(Value::as_str)
            .map(str::to_owned);
        match &paths.identifier {
            None => {
                let url = url?;
                let number = item["number"].as_u64().or_else(|| {
                    url.rsplit('/')
                        .next()
                        .and_then(|tail| tail.parse::<u64>().ok())
                });
                Some(Created {
                    number,
                    identifier: None,
                    url,
                })
            }
            Some(path) => {
                let identifier = at(item, path).and_then(|v| match v {
                    Value::String(s) if !s.is_empty() => Some(s.clone()),
                    Value::Number(n) => Some(n.to_string()),
                    _ => None,
                });
                if url.is_none() && identifier.is_none() {
                    return None;
                }
                Some(Created {
                    number: None,
                    identifier,
                    url: url.unwrap_or_default(),
                })
            }
        }
    };
    if let Some(found) = from(&answer["structuredContent"]) {
        return Some(found);
    }
    answer["content"].as_array()?.iter().find_map(|block| {
        let text = block["text"].as_str()?;
        from(&serde_json::from_str::<Value>(text).ok()?)
    })
}

/// `MOB-42`: a capital letter, then capitals, digits or `_`, a hyphen and digits. The
/// `save_issue` answer is unconfirmed until spec 382 slice 7, so anything else (a uuid in `id`)
/// is not shown as the issue's key (review of PR 430).
fn looks_like_key(identifier: &str) -> bool {
    let Some((team, number)) = identifier.rsplit_once('-') else {
        return false;
    };
    let mut team = team.chars();
    team.next().is_some_and(|c| c.is_ascii_uppercase())
        && team.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        && !number.is_empty()
        && number.chars().all(|c| c.is_ascii_digit())
}

/// The done card's title and line after ↵ made the ticket (R-20): the identifier (`MOB-42`) or
/// GitHub's number, and the link. A tracker with an identifier path says when the answer held
/// no link; GitHub's card is as in 0.2.
pub fn done(plan: &TicketPlan, created: Option<&Created>) -> (String, String) {
    let without_link = || {
        if plan.created.identifier.is_some() {
            "Made without a link".to_owned()
        } else {
            String::new()
        }
    };
    let Some(created) = created else {
        return ("Ticket created".to_owned(), without_link());
    };
    let title = match (&created.identifier, created.number) {
        (Some(identifier), _) if looks_like_key(identifier) => format!("{identifier} created"),
        (None, Some(number)) => format!("Ticket #{number} created"),
        _ => "Ticket created".to_owned(),
    };
    let line = if created.url.is_empty() {
        without_link()
    } else {
        created.url.clone()
    };
    (title, line)
}
