//! Actions that create something outside the app (specs/97-google-connectors, slice 9):
//! whether a tool runs, asks first or never runs, and the preview the card shows before Enter
//! (R-5, R-23). Email is draft-only (`CLAUDE.md`), and no tool changes, answers or deletes a
//! calendar event (spec 232 R-34). The card itself is the phase 3 preview card; this is what
//! it shows and what it guards.

use serde_json::Value;

use crate::commands::event::CREATE_EVENT;
use crate::connector_settings::AccountEntry;
use crate::connector_setup::{features, may_use, offered};
use crate::mail::draft::CREATE_DRAFT;
use crate::registry::{Connector, ToolAccess, glob};

/// What happens when a tool is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// A read tool: it runs.
    Run,
    /// Show the preview and wait for Enter (R-23).
    Confirm,
}

/// Whether `tool` may run for `account`, and how. Refused: a tool the preset never runs (such
/// as one that sends mail or deletes an event), a tool switched off, and a tool whose setup
/// switch is off for the account or whose scope it was not granted, which needs a new consent
/// (R-15; spec 232 R-33).
pub fn gate(connector: &Connector, account: &AccountEntry, tool: &str) -> Result<Gate, String> {
    if connector.forbidden_tools.iter().any(|p| glob(p, tool)) {
        // Generic: the forbidden tools are not all mail ones (spec 232 R-34).
        return Err(format!("{tool} never runs with this connector"));
    }
    let gate = match connector.access(tool) {
        ToolAccess::Read => Gate::Run,
        ToolAccess::Ask => Gate::Confirm,
        ToolAccess::Off => return Err(format!("{tool} is switched off")),
    };
    let action = connector.actions.iter().find(|a| a.tool == tool);
    if let Some(needs) = action.and_then(|a| a.needs.as_ref())
        && !may_use(connector, account, needs)
    {
        // A feature this version does not offer: no switch to name (review of PR 450).
        if !offered(connector, needs) {
            return Err(format!("{tool} is not available in this version"));
        }
        let place = format!("{} · {}", connector.name, account.label);
        if let Some(line) = implied_missing(connector, needs) {
            return Err(format!("{line} ({place})"));
        }
        let label = features(connector)
            .into_iter()
            .find(|f| &f.id == needs)
            .map_or(needs.clone(), |f| f.label);
        return Err(format!(
            "switch on \"{label}\" for {place} and sign in again"
        ));
    }
    Ok(gate)
}

/// The sign-in line of `feature` when it is an implied one (spec 232 R-33).
fn implied_missing<'a>(connector: &'a Connector, feature: &str) -> Option<&'a str> {
    let (server, optional) = feature.split_once('.')?;
    connector
        .server(server)?
        .implied
        .get(optional)
        .map(|entry| entry.missing.as_str())
}

/// What the preview card shows (R-23), and what Enter sends: the only copy of the account and of the
/// arguments, set by [`preview`] alone, so nothing else can be sent (spec 922, R-32).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub title: String,
    /// Each argument shown, with its label.
    pub lines: Vec<(String, String)>,
    /// The Enter button's words.
    pub enter: String,
    account: String,
    arguments: Value,
}

impl Preview {
    /// The account it goes to, such as `google:work`.
    pub fn account(&self) -> &str {
        &self.account
    }

    /// The name the user gave that account, such as `work`.
    pub fn label(&self) -> &str {
        let named = self.account.split_once(':');
        named.map_or(self.account.as_str(), |(_, label)| label)
    }

    /// The arguments of the one call.
    pub fn arguments(&self) -> &Value {
        &self.arguments
    }
}

fn shown(value: &Value) -> Option<String> {
    match value {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Array(list) if !list.is_empty() => Some(
            list.iter()
                .filter_map(|v| v.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        ),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// The tools whose preview says every argument (spec 922, R-32).
const WHOLE: [&str; 2] = [CREATE_EVENT, CREATE_DRAFT];

/// Whether an argument needs no line: it is always the same, and is so now (the user's own calendar,
/// nobody told, their signature), or another line says it (an event's When, the mail a draft replies to).
fn left_out(key: &str, value: &Value) -> bool {
    match key {
        "calendarId" => *value == "primary",
        "notificationLevel" => *value == "NONE",
        "includeSignature" => *value == true,
        "endTime" | "allDay" | "timeZone" | "replyToMessageId" => true,
        _ => false,
    }
}

/// What no line of `fields` says of `args`, each as it is, nested or empty too.
fn uncovered(fields: &[[String; 2]], args: &Value) -> Vec<(String, String)> {
    let says_all = |value: &Value| {
        let texts = |list: &Vec<Value>| list.iter().all(Value::is_string);
        shown(value).is_some() && value.as_array().is_none_or(texts)
    };
    let left = args
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, value)| {
            let covered = fields.iter().any(|[field, _]| field == *key) && says_all(value);
            !covered && !left_out(key, value)
        });
    left.map(|(key, value)| {
        let text = value.as_str().map(str::to_owned);
        (key.clone(), text.unwrap_or_else(|| value.to_string()))
    })
    .collect()
}

/// The preview of `tool` with `args`: the preset's title, labels and order, or every argument
/// when the preset has no preview for it.
pub fn preview(connector: &Connector, account: &AccountEntry, tool: &str, args: &Value) -> Preview {
    let place = format!("{} · {}", connector.name, account.label);
    let (title, lines, enter) = match connector.actions.iter().find(|a| a.tool == tool) {
        Some(action) => {
            let mut lines: Vec<(String, String)> = action
                .fields
                .iter()
                .filter_map(|[key, label]| Some((label.clone(), shown(args.get(key)?)?)))
                .collect();
            if WHOLE.contains(&tool) {
                lines.extend(uncovered(&action.fields, args));
            }
            let title = format!("{} in {place}", action.title);
            (title, lines, action.enter.clone())
        }
        None => (
            format!("Run {tool} in {place}"),
            args.as_object()
                .map(|map| {
                    map.iter()
                        .filter_map(|(k, v)| Some((k.clone(), shown(v)?)))
                        .collect()
                })
                .unwrap_or_default(),
            "Run".to_owned(),
        ),
    };
    Preview {
        title,
        lines,
        enter,
        account: account.id(),
        arguments: args.clone(),
    }
}
