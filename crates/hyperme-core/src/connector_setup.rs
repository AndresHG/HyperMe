//! The connector setup sheet as pure logic (specs/97-google-connectors, slice 6): the switches
//! a preset offers and the consent scopes they ask for (R-14, R-15), account labels and picking
//! an account by what the user said (R-11), the "In production" check (R-10a), and the Privacy
//! block (R-24). The network side is `hyperme_providers::setup`.

use serde::Serialize;

use crate::config::Connectors;
use crate::connector_settings::AccountEntry;
use crate::registry::{Connector, Implied, Registry, Server};

/// The longest label: a word the user says aloud.
const MAX_LABEL: usize = 20;

/// Refresh tokens that end within this long mean a project left in "Testing" (R-10a). Google
/// gives such projects 7-day refresh tokens (design.md, "Token life").
const TESTING_REFRESH_LIMIT_S: u64 = 8 * 86_400;

/// One switch in the sheet's "What Hyper can see" step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Feature {
    /// A server id (`calendar`), or `server.feature` for an optional scope (`gmail.drafts`).
    pub id: String,
    pub label: String,
    pub on_by_default: bool,
}

/// The switches a connector offers: one per server with a label, then one per optional scope
/// with a label. All start on unless the preset says otherwise; G-2 has drafts on in the
/// wizard, GitHub's private repositories start off (#339).
pub fn features(connector: &Connector) -> Vec<Feature> {
    let mut features = Vec::new();
    for server in &connector.servers {
        // A new sign-in asks the implied features with the server, so its switch says so.
        let implied_label = server.implied.values().find_map(|e| e.label.as_ref());
        if let Some(label) = implied_label.or(server.label.as_ref()) {
            features.push(Feature {
                id: server.id.clone(),
                label: label.clone(),
                on_by_default: true,
            });
        }
        for (feature, label) in &server.optional_labels {
            features.push(Feature {
                id: format!("{}.{feature}", server.id),
                label: label.clone(),
                on_by_default: !server.off_by_default.contains(feature),
            });
        }
    }
    features
}

/// The implied features a connector offers now (`calendar.events_write`), each with its entry:
/// no switch of their own, asked whenever their server is on (spec 232 R-32).
fn implied(connector: &Connector) -> impl Iterator<Item = (String, &Server, &Implied)> {
    connector.servers.iter().flat_map(|server| {
        server
            .implied
            .iter()
            .map(move |(feature, entry)| (format!("{}.{feature}", server.id), server, entry))
    })
}

/// The features a sign-in saves: the switches the user left on, then each implied feature
/// whose server is on (spec 232 R-32). Saved explicitly, so the account keeps them.
pub fn sign_in_features(connector: &Connector, chosen: &[String]) -> Vec<String> {
    let mut features = chosen.to_vec();
    for (id, server, _) in implied(connector) {
        if chosen.contains(&server.id) && !features.contains(&id) {
            features.push(id);
        }
    }
    features
}

/// Whether the provider granted every scope of `feature` to `account`, a granted wider scope
/// covering a narrower one (spec 232 R-33). For an implied feature (`server.feature`), an
/// account with no scopes recorded signed in before they were, so it has not. A server
/// (`gmail`) is checked against its own scopes only once scopes are recorded (#668), so an
/// older account that saved it keeps it. So is a switch the user saved (drafts, Linear's write,
/// GitHub's private repositories, #990): one the provider left out reads as off, and an account
/// with no scopes recorded keeps it, as before.
fn granted(connector: &Connector, account: &AccountEntry, feature: &str) -> bool {
    let (server_id, optional) = match feature.split_once('.') {
        Some((server, optional)) => (server, Some(optional)),
        None => (feature, None),
    };
    let Some(server) = connector.server(server_id) else {
        return false;
    };
    let scopes = match optional {
        None => &server.scopes,
        Some(optional) => server
            .optional_scopes
            .get(optional)
            .map_or(&[][..], Vec::as_slice),
    };
    let Some(granted) = &account.granted_scopes else {
        return optional.is_none_or(|optional| !server.implied.contains_key(optional));
    };
    scopes.iter().all(|scope| {
        granted.contains(scope)
            || granted.iter().any(|g| {
                connector
                    .scope_covers
                    .get(g)
                    .is_some_and(|covered| covered.contains(scope))
            })
    })
}

/// Whether this version offers `feature`: a switch of the setup sheet, or an implied feature.
pub fn offered(connector: &Connector, feature: &str) -> bool {
    features(connector).iter().any(|f| f.id == feature)
        || implied(connector).any(|(id, _, _)| id == feature)
}

/// Whether `account` may use `feature`: offered now, saved among its switches and granted by
/// the provider (spec 232 R-33, R-36).
/// An account with no saved switches has the defaults, which never hold an implied feature.
pub fn may_use(connector: &Connector, account: &AccountEntry, feature: &str) -> bool {
    offered(connector, feature)
        && features_on(connector, account).iter().any(|f| f == feature)
        && granted(connector, account, feature)
}

/// The features `account` may not use yet that a new sign-in would give it, each with the
/// account row's line: an implied feature whose server is on ("Sign in again to let Hyper add
/// events", spec 232 R-33), and a server with a `missing` line that the account has
/// not saved or, with scopes recorded, was not granted ("Sign in again to let Hyper read your
/// mail", #668), and a saved switch with an `optional_missing` line that, with scopes recorded,
/// was not granted while its server may be used ("Sign in again to let Hyper save drafts",
/// #990). The app never asks on its own, and nothing here writes or signs in.
pub fn missing(connector: &Connector, account: &AccountEntry) -> Vec<(String, String)> {
    let on = features_on(connector, account);
    let implied = implied(connector)
        .filter(|(_, server, _)| on.contains(&server.id))
        .map(|(id, _, entry)| (id, &entry.missing));
    let servers = connector
        .servers
        .iter()
        .filter_map(|server| Some((server.id.clone(), server.missing.as_ref()?)));
    // #990: a saved switch the provider left out, while its server may be used (otherwise the
    // server's own line, whose sheet keeps the switch ticked, is the one to show).
    let switches = connector.servers.iter().flat_map(|server| {
        server
            .optional_missing
            .iter()
            .map(move |(feature, line)| (server, format!("{}.{feature}", server.id), line))
    });
    let switches = switches
        .filter(|(server, id, _)| on.contains(id) && may_use(connector, account, &server.id))
        .map(|(_, id, line)| (id, line));
    implied
        .chain(servers)
        .chain(switches)
        .filter(|(id, _)| !may_use(connector, account, id))
        .map(|(id, line)| (id, line.clone()))
        .collect()
}

/// The switches the sheet opens with from the `missing` line of `feature`: the account's own,
/// plus `feature` when it is a server with a switch of its own (#668: the mail line ticks mail).
/// An implied feature has no switch; `sign_in_features` adds it when its server is on. Optional
/// switches such as drafts stay as saved. The plain "Sign in again" keeps `features_on`.
pub fn features_for_missing(
    connector: &Connector,
    account: &AccountEntry,
    feature: &str,
) -> Vec<String> {
    let mut features = features_on(connector, account);
    if !feature.contains('.') && !features.iter().any(|f| f == feature) {
        features.push(feature.to_owned());
    }
    features
}

/// The implied features' lines for the setup sheet and Privacy (spec 232 R-35a).
pub fn notes(connector: &Connector) -> Vec<String> {
    implied(connector)
        .filter_map(|(_, _, entry)| entry.note.clone())
        .collect()
}

/// The words of the account switch for "the default when none is said", if an action of the
/// connector has one ("Default for events", spec 232 R-26).
pub fn default_label(connector: &Connector) -> Option<String> {
    connector
        .actions
        .iter()
        .find_map(|a| a.default_label.clone())
}

/// The switches that are on for an account: its saved ones, or the defaults.
pub fn features_on(connector: &Connector, account: &AccountEntry) -> Vec<String> {
    if account.features.is_empty() {
        features(connector)
            .into_iter()
            .filter(|f| f.on_by_default)
            .map(|f| f.id)
            .collect()
    } else {
        account.features.clone()
    }
}

/// The scopes for a consent with `on` switched on (AC-7): each server's scopes, then its
/// optional ones, never one the preset forbids. An optional scope needs its server on.
pub fn consent_scopes(connector: &Connector, on: &[String]) -> Result<Vec<String>, String> {
    if on.is_empty() {
        return Err("switch on at least one thing Hyper may see".to_owned());
    }
    let offered = features(connector);
    let mut scopes: Vec<String> = Vec::new();
    let mut add = |list: &[String]| {
        for scope in list {
            if !scopes.contains(scope) {
                scopes.push(scope.clone());
            }
        }
    };
    let implied: Vec<String> = implied(connector).map(|(id, _, _)| id).collect();
    for id in on {
        if !offered.iter().any(|f| &f.id == id) && !implied.contains(id) {
            return Err(format!("{} has no switch {id:?}", connector.name));
        }
        let (server_id, optional) = match id.split_once('.') {
            Some((server, feature)) => (server, Some(feature)),
            None => (id.as_str(), None),
        };
        let server = connector
            .server(server_id)
            .ok_or_else(|| format!("{} has no server {server_id:?}", connector.name))?;
        match optional {
            None => add(&server.scopes),
            Some(feature) => {
                if !on.iter().any(|other| other == server_id) {
                    return Err(format!(
                        "{:?} needs {:?} on too",
                        server
                            .optional_labels
                            .get(feature)
                            .map_or(id.as_str(), String::as_str),
                        server.label.as_deref().unwrap_or(server_id)
                    ));
                }
                add(server
                    .optional_scopes
                    .get(feature)
                    .map_or(&[], Vec::as_slice));
            }
        }
    }
    // A wider scope asked for makes the narrower ones it covers redundant (#339).
    let covered: Vec<String> = scopes
        .iter()
        .filter_map(|s| connector.scope_covers.get(s))
        .flatten()
        .cloned()
        .collect();
    scopes.retain(|s| !covered.contains(s));
    if let Some(bad) = scopes
        .iter()
        .find(|s| connector.forbidden_scopes.contains(s))
    {
        return Err(format!("{bad} is never asked for"));
    }
    Ok(scopes)
}

/// A label as stored: trimmed and lowercased, one short word (letters, digits, `-`, `_`).
/// The label a new account gets, checked before the sign-in opens the browser (#216): an empty
/// field becomes "personal", the sheet's placeholder; anything else must be a usable label.
pub fn account_label(input: &str) -> Result<String, String> {
    if input.trim().is_empty() {
        return Ok("personal".to_owned());
    }
    label_of(input)
}

fn label_of(label: &str) -> Result<String, String> {
    let label = label.trim().to_lowercase();
    let valid = !label.is_empty()
        && label.chars().count() <= MAX_LABEL
        && label.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && label
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if valid {
        Ok(label)
    } else {
        Err(format!(
            "a label is one word you can say, such as \"personal\" or \"work\", up to \
             {MAX_LABEL} letters"
        ))
    }
}

/// Adds the account after a sign-in, or replaces its switches when it signed in again, with
/// the scopes the provider granted this time, when it said (spec 232 R-33).
pub fn add_account(
    connectors: &mut Connectors,
    connector: &str,
    label: &str,
    features: &[String],
    granted: Option<&[String]>,
) -> Result<String, String> {
    let label = label_of(label)?;
    let granted_scopes = granted.map(<[String]>::to_vec);
    if let Some(entry) = connectors
        .accounts
        .iter_mut()
        .find(|a| a.connector == connector && a.label == label)
    {
        entry.features = features.to_vec();
        entry.enabled = true;
        entry.granted_scopes = granted_scopes;
        return Ok(entry.id());
    }
    let entry = AccountEntry {
        connector: connector.to_owned(),
        label,
        enabled: true,
        features: features.to_vec(),
        default_repo: None,
        repos: Vec::new(),
        default_destination: None,
        destinations: Vec::new(),
        granted_scopes,
        default_events: false,
    };
    let id = entry.id();
    connectors.accounts.push(entry);
    Ok(id)
}

/// Removes a disconnected account (`google:work`) from the config (R-12).
pub fn remove_account(connectors: &mut Connectors, account: &str) -> Result<(), String> {
    let before = connectors.accounts.len();
    connectors.accounts.retain(|a| a.id() != account);
    if connectors.accounts.len() == before {
        return Err(format!("{account} is not a connected account"));
    }
    Ok(())
}

/// The account a request means (AC-5): the one whose label it says ("in my work calendar"),
/// else the first account that is on. A label of an account that is off picks nothing.
pub fn account_for<'a>(
    text: &str,
    connector: &str,
    connectors: &'a Connectors,
) -> Option<&'a AccountEntry> {
    let words: Vec<String> = text
        .to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_'))
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect();
    let accounts = || {
        connectors
            .accounts
            .iter()
            .filter(|a| a.connector == connector)
    };
    if let Some(named) = accounts().find(|a| words.contains(&a.label)) {
        return named.enabled.then_some(named);
    }
    accounts().find(|a| a.enabled)
}

/// Whether a refresh token that ends in `refresh_expires_in` seconds comes from a project left
/// in "Testing" (R-10a). `None`: the token does not expire.
pub fn in_testing(refresh_expires_in: Option<u64>) -> bool {
    refresh_expires_in.is_some_and(|seconds| seconds <= TESTING_REFRESH_LIMIT_S)
}

/// One connected account in the Privacy block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct PrivacyAccount {
    pub title: String,
    /// What Hyper reads, in the sheet's words.
    pub reads: Vec<String>,
    /// That the service may ask before HyperMe reads, and who keeps the choice
    /// (specs/166-gmail-approvals, R-21).
    pub approvals: String,
    /// What else it lets HyperMe do, in plain words (spec 232 R-35a).
    pub notes: Vec<String>,
}

/// Privacy → Connected accounts (R-24), in plain words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Privacy {
    pub accounts: Vec<PrivacyAccount>,
    pub where_it_goes: String,
    pub kept: String,
    /// What a Draft, a summary or a follow-up about a mail sends (spec 381, R-34).
    pub mail_requests: String,
}

/// Spec 381 R-34, in plain words: what leaves the Mac when the user asks about one mail.
pub const MAIL_REQUESTS: &str = "HyperMe sends the last messages of one mail thread to your \
     answers model provider, and only when you ask for a draft, a summary or a follow-up about \
     that thread. Nothing else is sent to sort or list your mail.";

/// The Privacy block for the connected accounts.
pub fn privacy(registry: &Registry, connectors: &Connectors) -> Privacy {
    let accounts = connectors
        .accounts
        .iter()
        .filter_map(|account| {
            let connector = registry.get(&account.connector)?;
            let on = features_on(connector, account);
            // The implied features' words only where the account may use them (review of
            // PR 450): an account signed in before reads its calendar but adds nothing.
            let usable: Vec<&Implied> = implied(connector)
                .filter(|(id, _, _)| may_use(connector, account, id))
                .map(|(_, _, entry)| entry)
                .collect();
            let reads = features(connector)
                .into_iter()
                .filter(|f| on.contains(&f.id))
                // #990: an optional switch only where it was granted (drafts left unticked).
                .filter(|f| !f.id.contains('.') || may_use(connector, account, &f.id))
                .map(|f| match connector.server(&f.id) {
                    Some(server) => server
                        .implied
                        .values()
                        .filter(|e| usable.contains(e))
                        .find_map(|e| e.label.clone())
                        .or_else(|| server.label.clone())
                        .unwrap_or(f.label),
                    None => f.label,
                })
                .collect();
            Some(PrivacyAccount {
                title: format!("{} · {}", connector.name, account.label),
                reads,
                approvals: format!(
                    "{0} may ask for your OK before HyperMe reads some of it. {0} keeps your \
                     choice, not HyperMe.",
                    connector.name
                ),
                notes: usable.iter().filter_map(|e| e.note.clone()).collect(),
            })
        })
        .collect();
    // G-3, R-21, R-18, R-19.
    Privacy {
        accounts,
        where_it_goes: "Calendar and mail content leaves this Mac only for your own language \
                        model provider, under your key, and only when you ask: for a summary, a \
                        draft or an answer to your question."
            .to_owned(),
        kept: "Events are kept from 1 day back to 7 days ahead and mail details (sender, \
               subject, snippet) for 14 days, then deleted. Mail bodies are never kept on disk."
            .to_owned(),
        mail_requests: MAIL_REQUESTS.to_owned(),
    }
}
