//! The connector registry (specs/97-google-connectors, slice 4): presets as data plus the
//! user's custom MCP servers, each a [`Connector`] with its servers, how it signs in, its tool
//! defaults and its pulls. Nothing here is network code or knows a service: Google is
//! `presets/google.toml`, and a new preset is a new file (R-1, R-2, AC-1).
//!
//! Tool defaults (R-5): each tool is read, ask before, or off. Lists in the preset name tools
//! or `*` patterns; a tool no list names asks before, unless the preset says `unlisted = "off"`
//! (spec 382 R-12), and when lists overlap the strictest wins. A job's allowlist may hold read
//! tools only (R-22, AC-10).
//!
//! Previews (spec 382 R-1): a preset may wait for the 0.2 or the 0.3 preview switch. A 0.3
//! preset is left out of [`Registry::connectors`] and [`Registry::get`] until the registry is
//! told the 0.3 switch is on ([`Registry::with_v0_3`]), so a path that forgets to ask hides it.

use std::collections::{BTreeMap, HashSet};
use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::looks_like_secret;

/// The presets that ship with HyperMe, as (file name, text).
const BUILT_IN: &[(&str, &str)] = &[
    ("google.toml", include_str!("../presets/google.toml")),
    ("github.toml", include_str!("../presets/github.toml")),
    ("linear.toml", include_str!("../presets/linear.toml")),
];

/// Why a preset or a custom server was refused. Names the file or entry and the reason; never
/// carries a secret's value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryError(pub String);

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RegistryError {}

/// What a tool may do without the user (R-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum ToolAccess {
    /// Runs on its own, and may be in a job's allowlist.
    Read,
    /// Shows a preview and waits for Enter.
    Ask,
    /// Never runs.
    Off,
}

/// Tool names or `*` patterns for each access level.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize, Serialize)]
// Strict, unlike the rest of config.toml (#327): a connector save rewrites the whole
// [connectors] block from these structs, so a key they do not know would be lost.
#[serde(deny_unknown_fields)]
pub struct ToolLists {
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub read: Vec<String>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ask: Vec<String>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub off: Vec<String>,
}

impl ToolLists {
    pub fn is_empty(&self) -> bool {
        self.read.is_empty() && self.ask.is_empty() && self.off.is_empty()
    }

    /// The access for `tool`: the strictest list that matches it, or ask before.
    pub fn access(&self, tool: &str) -> ToolAccess {
        self.listed(tool).unwrap_or(ToolAccess::Ask)
    }

    /// The strictest list that matches `tool`, if any does.
    pub fn listed(&self, tool: &str) -> Option<ToolAccess> {
        let matches = |list: &[String]| list.iter().any(|pattern| glob(pattern, tool));
        if matches(&self.off) {
            Some(ToolAccess::Off)
        } else if matches(&self.ask) {
            Some(ToolAccess::Ask)
        } else if matches(&self.read) {
            Some(ToolAccess::Read)
        } else {
            None
        }
    }
}

/// `*` matches any run of characters, including none; everything else matches itself.
pub(crate) fn glob(pattern: &str, name: &str) -> bool {
    let mut parts = pattern.split('*');
    let first = parts.next().unwrap_or_default();
    let Some(mut rest) = name.strip_prefix(first) else {
        return false;
    };
    let parts: Vec<&str> = parts.collect();
    let Some((last, middle)) = parts.split_last() else {
        return rest.is_empty();
    };
    for part in middle {
        match rest.find(part) {
            Some(at) => rest = &rest[at + part.len()..],
            None => return false,
        }
    }
    rest.len() >= last.len() && rest.ends_with(last)
}

/// A declarative pull (G-5): call `tool` on `server` with `args`, keep these fields, store them
/// in `into`. Run without a model by the sync jobs of #92.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pull {
    pub server: String,
    pub tool: String,
    /// Arguments, of any TOML type (spec 382: `limit = 100`, `fields = [...]`);
    /// `{yesterday_start}`, `{today_start}`, `{today_plus_7}` and `{now}` are filled in strings
    /// at run time.
    #[serde(default)]
    pub args: BTreeMap<String, Value>,
    /// Paths of the fields kept from each item, for documentation and review.
    #[serde(default)]
    pub keep: Vec<String>,
    /// Where the items are in the tool's answer (`items`); empty when it is the list itself.
    #[serde(default)]
    pub list: String,
    /// Each stored field and the path it comes from; `a|b` takes the first that is there.
    #[serde(default)]
    pub fields: BTreeMap<String, String>,
    /// Also mirror each item as a task (R-27).
    #[serde(default)]
    pub mirror: bool,
    /// Mail: items with any of these labels are not counted or mirrored (R-26).
    #[serde(default)]
    pub exclude_labels: Vec<String>,
    /// Mail: the label on the last message that means the account wrote last (R-26, R-27).
    pub done_label: Option<String>,
    /// A link back to the item, with `{id}` filled in, when the answer has none.
    pub link: Option<String>,
    /// Mail: the read tool that fetches a body on demand, its id argument and the path of the
    /// text in its answer (R-18).
    pub body_tool: Option<String>,
    pub body_arg: Option<String>,
    pub body_path: Option<String>,
    /// Mail: how the body tool reads a whole thread for a draft or a summary (spec 381 R-14),
    /// as data: the extra arguments, where the messages are and which fields are read.
    pub thread: Option<ThreadRead>,
    /// Mail: the read-only search a summary runs in the mail service when no cached thread
    /// matches (issue 644, AC-8): the pull's own tool, with these arguments over `args` and
    /// `{words}` filled with the user's words. Empty: no such search.
    #[serde(default)]
    pub search: BTreeMap<String, Value>,
    /// Mail: an open mirrored task whose thread the search did not return is read now and then
    /// with the body tool and the thread read (issue #608): kept open with its real subject
    /// while any message has this label, closed otherwise. Without it, such tasks are left alone.
    pub inbox_label: Option<String>,
    /// Mail: labels that mean a message was deleted; a thread is gone when all of its messages
    /// have one (issue #608).
    #[serde(default)]
    pub gone_labels: Vec<String>,
    /// Mail: messages with any of these labels are left out when a missing thread is read, such
    /// as an unsent draft (issue #608).
    #[serde(default)]
    pub skip_labels: Vec<String>,
    /// Mail: the one extra search each pull runs when open mirrored tasks are missing from its
    /// answer (issue #651, AC-3): the pull's own tool, with these arguments over `args` and
    /// `{days}` filled with the days back to the oldest such task, plus the 7 days a thread
    /// waits. Its answer names the threads still in the inbox, which are kept; the others are
    /// read with the body tool, but only when every page was read (`cursor`). Empty or without
    /// a cursor: missing tasks are left alone.
    #[serde(default)]
    pub recheck: BTreeMap<String, Value>,
    /// Mail: the sender local parts that never wait for an answer (issue #653), compared with
    /// the whole local part of the last message's sender, `+tag` dropped, case and the
    /// separators `-`, `_` and `.` folded.
    #[serde(default)]
    pub no_reply: Vec<String>,
    /// Issues: the "ask before" tool that closes an item at its source when its task is ticked
    /// done, and the arguments always sent with it (spec 92 slice 11, D-5).
    pub close_tool: Option<String>,
    #[serde(default)]
    pub close_args: BTreeMap<String, String>,
    /// Issues: the read tool that looks up one issue missing from the list before its task
    /// changes, and the arguments always sent with it (coordinator's review of PR 346).
    pub check_tool: Option<String>,
    #[serde(default)]
    pub check_args: BTreeMap<String, Value>,
    /// Issues: the one argument that names the issue to check, filled with the task's stored
    /// reference (Linear: `id`). Without it, GitHub's `owner`, `repo` and `issue_number` from
    /// the link (spec 382).
    pub check_id: Option<String>,
    /// Issues: the same for the close tool (Linear: `id`).
    pub close_id: Option<String>,
    /// Issues: how the check tool's answer says an issue is done or gone (Linear: `statusType`
    /// `completed` or `canceled`). Without it, GitHub's `state` reading.
    pub done: Option<Done>,
    /// Issues: run the pages once per value of an argument, complete only when every value was
    /// (Linear: `state` `unstarted`, then `started`; L-3).
    pub over: Option<Over>,
    /// Issues: pages by a cursor instead of a page number (Linear: `cursor` and `hasNextPage`).
    /// Calendar: every page of the events. Mail: only the `recheck` search pages, up to 5
    /// (issue #651).
    pub cursor: Option<Cursor>,
    /// Issues: the read tool and path that say who the account is, read once per pull
    /// (Linear: `get_user` `me`, `id`). Without it, GitHub's login common to the list.
    pub me: Option<Me>,
    /// Issues: the argument that names the page, when the tool pages its answer, and the page
    /// size asked for, by argument (GitHub: `page`, `perPage = 100`).
    pub page_arg: Option<String>,
    #[serde(default)]
    pub page_size: BTreeMap<String, u32>,
    /// The items this pull mirrors carry titles from outside: each task it writes is marked
    /// untrusted, so its title reaches a model only as data (#389; spec 382 R-26).
    #[serde(default)]
    pub untrusted: bool,
    pub into: String,
}

/// How a mail pull's body tool reads one thread (spec 381 R-14, design "Reading a thread"):
/// `args` are sent with the thread's id, `list` is where the messages are in the answer, and
/// `fields` maps what is read (`id`, `sender`, `to`, `cc`, `date`, `subject`, `body`) to its
/// path in a message. Nothing else is read.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThreadRead {
    #[serde(default)]
    pub args: BTreeMap<String, Value>,
    pub list: String,
    pub fields: BTreeMap<String, String>,
}

/// Which values of a check answer's field finish a mirrored task (spec 382 R-23).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Done {
    pub field: String,
    /// Done at the source: the task is done.
    #[serde(default)]
    pub done: Vec<String>,
    /// Gone at the source: the task is dropped.
    #[serde(default)]
    pub dropped: Vec<String>,
}

/// One argument and the values a pull runs its pages over (spec 382 R-22).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Over {
    pub arg: String,
    pub values: Vec<String>,
}

/// Cursor paging: the argument sent, and the answer's paths of the next cursor and of "more".
/// Without `more`, a next cursor in the answer is what says more pages follow (Google's
/// `nextPageToken`, left out on the last page; issue #554).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cursor {
    pub arg: String,
    pub next: String,
    #[serde(default)]
    pub more: Option<String>,
}

/// The read tool that names the account's own user, and the path of its id in the answer.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Me {
    pub tool: String,
    #[serde(default)]
    pub args: BTreeMap<String, Value>,
    pub path: String,
}

/// How a connector's server is reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Transport {
    /// A remote server over streamable HTTP.
    Http(String),
    /// A local server started as a command, over standard input and output.
    Command { program: String, args: Vec<String> },
}

/// One MCP server of a connector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    pub id: String,
    pub transport: Transport,
    /// The OAuth scopes this server always needs.
    pub scopes: Vec<String>,
    /// Scopes asked for only when the named feature is switched on, such as `drafts`.
    pub optional_scopes: BTreeMap<String, Vec<String>>,
    /// The switch that turns this server on in the setup sheet, in plain words.
    pub label: Option<String>,
    /// The switch for each optional scope, by feature.
    pub optional_labels: BTreeMap<String, String>,
    /// Optional features whose switch starts off, such as GitHub's private repositories.
    pub off_by_default: Vec<String>,
    /// Optional features with no switch of their own, asked whenever the server is on while
    /// their preview switch is on (spec 232 R-32: adding events, with the calendar).
    pub implied: BTreeMap<String, Implied>,
    /// The provider's daily quota for this server, in units (R-20).
    pub daily_units: Option<u32>,
    /// What each tool costs in units; a tool not named costs 1.
    pub units: BTreeMap<String, u32>,
    /// The preview switch the whole server waits for (#667: Gmail waits for 0.3). While it is
    /// off the registry marks it not offered, so the sign-in neither offers nor asks for it.
    pub preview: Preview,
    /// Whether this version offers the server at sign-in: false while its preview switch is
    /// off (set by the registry; #667).
    pub offered: bool,
    /// The account row's line when the server is offered but the account has not got it, such
    /// as mail for an account connected before 0.3 (#668, as `Implied::missing`).
    pub missing: Option<String>,
}

/// An optional feature with no switch of its own (spec 232 R-32, R-33, R-35a): signed in with
/// its server whenever its preview switch is on. With the switch off the registry leaves it
/// out, with its scopes and the actions that need it, so the consent is the earlier one.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Implied {
    /// The preview switch it waits for; only `"v0_3"` for now.
    pub preview: String,
    /// The server's switch in the setup sheet while the feature is offered, saying both, and
    /// its line in Privacy for an account that may use it.
    pub label: Option<String>,
    /// One line in the setup sheet and Privacy saying what it lets HyperMe do (R-35a).
    pub note: Option<String>,
    /// The account row's line when an account may not use it yet and needs a new sign-in.
    pub missing: String,
}

/// Help for setting up a connector's own OAuth client (G-1), from the preset.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    /// The page where the user creates their client.
    pub client_url: String,
    /// The page where the user sets the client's project to "In production" (R-10a).
    pub production_url: Option<String>,
    /// Shell commands for the "Use gcloud instead" path, copied as text, never run.
    #[serde(default)]
    pub commands: Vec<String>,
}

/// The OAuth endpoints and consent parameters of a connector (RFC 8252).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OAuthEndpoints {
    pub auth_url: String,
    pub token_url: String,
    pub revoke_url: Option<String>,
    pub extra_auth_params: Vec<(String, String)>,
    /// A custom server's client id, when the user gave one. A preset's comes from its setup.
    pub client_id: Option<String>,
}

/// A connector that signs in with the OAuth device flow (RFC 8628) of an app HyperMe
/// registered: a public client ID and no client secret (#339).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceEndpoints {
    /// Where HyperMe asks for a device code.
    pub device_url: String,
    /// Where HyperMe polls for the token.
    pub token_url: String,
    /// The app's public client ID.
    pub client_id: String,
    /// The only page HyperMe opens for the user's code: an answer naming another is refused,
    /// since `open` would take any scheme or app (coordinator's review of PR 342).
    pub verification_page: String,
    /// Where the user makes a token to paste instead.
    pub token_page: String,
    /// Where the user takes access back; HyperMe cannot revoke without a client secret.
    pub applications_page: String,
}

/// How a connector signs in. Tokens and client secrets live in the keychain, never here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Auth {
    OAuth(OAuthEndpoints),
    /// The device flow, or a token the user pasted instead (#339).
    Device(DeviceEndpoints),
    /// OAuth whose endpoints are discovered at sign-in (RFC 9728, RFC 8414) from the MCP
    /// server, accepted only from this pinned issuer, with a client registered at sign-in
    /// (RFC 7591; spec 382 R-3 to R-5). The preset holds no endpoint.
    Discovered {
        issuer: String,
    },
    /// A bearer token the user pasted, kept in the keychain.
    Bearer,
    None,
}

/// The preview switch a connector waits for (spec 382 R-1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Preview {
    /// Offered whatever the switch says.
    #[default]
    None,
    /// Offered with the 0.3 switch on (docs/plans/2026-12-01-v0-3.md).
    V0_3,
}

impl Preview {
    /// Whether a connector at this level is offered and used with the 0.3 switch as given.
    pub fn allowed(self, v0_3: bool) -> bool {
        match self {
            Preview::None => true,
            Preview::V0_3 => v0_3,
        }
    }
}

/// A preset's `preview`: `"v0_3"`, or `false`. `true` and `"v0_2"` (0.2, as GitHub said since
/// #339) still parse and mean no switch: the 0.2 switch was removed on 4 December 2026.
#[derive(Deserialize)]
#[serde(untagged)]
enum PreviewFile {
    Flag(bool),
    Version(String),
}

impl PreviewFile {
    fn level(&self) -> Result<Preview, String> {
        match self {
            PreviewFile::Flag(false) => Ok(Preview::None),
            PreviewFile::Flag(true) => Ok(Preview::None),
            PreviewFile::Version(v) if v == "v0_2" => Ok(Preview::None),
            PreviewFile::Version(v) if v == "v0_3" => Ok(Preview::V0_3),
            PreviewFile::Version(v) => {
                Err(format!("preview {v:?} must be true, \"v0_2\" or \"v0_3\""))
            }
        }
    }
}

/// What a tool no list names may do: ask before (the default), or off (spec 382 R-12). Never
/// read: a new tool must not run on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Unlisted {
    Ask,
    Off,
}

/// A preset or a custom server, ready for the rest of the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connector {
    pub id: String,
    pub name: String,
    /// Shipped with HyperMe rather than added by the user.
    pub builtin: bool,
    /// The preview switch it waits for (docs/plans/2026-11-29-v0-2.md, spec 382 R-1).
    pub preview: Preview,
    /// False until the tool names were checked against the live servers.
    pub tools_verified: bool,
    pub auth: Auth,
    pub servers: Vec<Server>,
    pub tools: ToolLists,
    /// The default for a tool no list in `tools` names: ask before, or off (spec 382 R-12).
    pub unlisted: ToolAccess,
    /// A custom server's guard on tools that send or post ([`send_like`]; #380, owner,
    /// 6 December 2026): off when no list names them, until the user switches them on, and never
    /// read, so each call shows its preview and waits for Enter.
    pub guard_send_like: bool,
    /// The user's switches from Settings (exact tool names), which win over `tools`.
    pub user_tools: ToolLists,
    pub pulls: Vec<Pull>,
    /// Scopes this connector never asks for, whatever is switched on (R-14).
    pub forbidden_scopes: Vec<String>,
    /// Scopes that include others: when both are asked for, only the wider one is sent.
    pub scope_covers: BTreeMap<String, Vec<String>>,
    pub setup: Option<Setup>,
    /// Tool patterns that never run, whatever the user switches (Google: anything that sends
    /// mail, since email is draft-only).
    pub forbidden_tools: Vec<String>,
    /// How each "ask before" tool is previewed (R-23).
    pub actions: Vec<Action>,
}

/// The preview of an "ask before" tool (R-23), from the preset.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    pub tool: String,
    /// The card's title, such as "New draft".
    pub title: String,
    /// The Enter button's words, such as "Save draft".
    pub enter: String,
    /// The setup switch the tool needs, such as `gmail.drafts`.
    pub needs: Option<String>,
    /// The arguments shown, in order, each with its label: `[["to", "To"], ...]`.
    #[serde(default)]
    pub fields: Vec<[String; 2]>,
    /// This tool creates a ticket: the built-in `create_ticket` command calls it (spec 27
    /// slice 7).
    #[serde(default)]
    pub ticket: bool,
    /// Only a built-in plan calls this tool: `ToolRegistry::with_connector` never offers it to
    /// the router with the server's own schema, whatever its switch says (#390; specs 232
    /// and 382).
    #[serde(default)]
    pub plan_only: bool,
    /// The account row's switch that makes an account the one this action goes to when none
    /// is said, such as "Default for events" (spec 232 R-26), kept as `default_events`.
    pub default_label: Option<String>,
    /// The server the tool is on, when the connector has more than one.
    pub server: Option<String>,
    /// Arguments always sent, whatever the user said, such as `method = "create"`.
    #[serde(default)]
    pub fixed: BTreeMap<String, String>,
    /// Ticket actions: the card's label for where the ticket goes and the arguments it fills
    /// (spec 382 R-14). Default GitHub's: "Repository", `owner` and `repo` from `owner/name`.
    #[serde(default)]
    pub destination: Destination,
    /// Ticket actions: the argument that takes the ticket's text (default `body`; Linear
    /// `description`).
    #[serde(default = "default_text_arg")]
    pub text_arg: String,
    /// Ticket actions: where the created issue's link and key are in the answer (R-20).
    #[serde(default)]
    pub created: CreatedPaths,
    /// Ticket actions: the marker the tracker turns into a mention that notifies someone
    /// (Linear `@`): the card names who will be notified before ↵ (spec 382 R-34). None for
    /// GitHub, whose card is unchanged.
    pub mentions: Option<String>,
    /// Ticket actions: how to look for open issues like the new one when its card opens (spec
    /// 382 R-27). Used only with the 0.3 switch on; none, no search.
    pub similar: Option<Similar>,
}

/// The search for similar open issues beside a ticket's card (spec 382 R-27 to R-30): a read
/// tool, its arguments with `{title}`, `{title_words}` and `{destination}` filled in strings,
/// and where the answer's issues and their fields are.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Similar {
    pub tool: String,
    #[serde(default)]
    pub args: BTreeMap<String, Value>,
    /// The list of issues in the answer (`issues`, `items`); empty for the answer itself.
    pub list: String,
    pub fields: SimilarFields,
    /// The states an open issue may have; others (completed, canceled, closed) are left out.
    pub open: Vec<String>,
    /// The hosts an issue's link may be on (`github.com`, `linear.app`): a link anywhere else
    /// is not offered on the card. None listed, no links.
    #[serde(default)]
    pub hosts: Vec<String>,
}

/// Paths of a similar issue's fields. Not `key`: the preset check refuses it as a likely
/// secret.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SimilarFields {
    pub identifier: String,
    pub title: String,
    pub url: Option<String>,
    pub state: String,
}

/// Where a ticket goes: the card's label and the arguments filled from the destination.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Destination {
    pub label: String,
    /// One argument takes the destination whole (Linear `team`); two take `owner/name` split
    /// on `/` (GitHub `owner`, `repo`).
    pub args: Vec<String>,
    /// Where Settings finds the destinations the account can see (Linear's teams, spec 382
    /// R-15); none means the user types them (GitHub's repositories).
    #[serde(default)]
    pub list: Option<DestinationList>,
}

impl Default for Destination {
    fn default() -> Self {
        Destination {
            label: "Repository".to_owned(),
            args: vec!["owner".to_owned(), "repo".to_owned()],
            list: None,
        }
    }
}

/// A read tool that lists an account's destinations, and where each one's id (the value the
/// destination argument takes) and name are in its answer.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DestinationList {
    pub tool: String,
    /// The answer's key that holds the list (`teams`).
    pub list: String,
    /// Each item's key with the id (`key`, such as `MOB`).
    pub id: String,
    /// Each item's key with the name (`name`).
    pub name: String,
    /// Cursor paging, as a pull's: every page is read, up to a bound.
    #[serde(default)]
    pub cursor: Option<Cursor>,
}

fn default_text_arg() -> String {
    "body".to_owned()
}

/// Paths in a ticket tool's answer: the link (`a|b` takes the first there), and the issue's
/// identifier (`MOB-42`), or none to read GitHub's number from the link. Not `key`: the preset
/// check refuses a key named so as a likely secret.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreatedPaths {
    #[serde(default = "default_created_url")]
    pub url: String,
    pub identifier: Option<String>,
}

impl Default for CreatedPaths {
    fn default() -> Self {
        CreatedPaths {
            url: default_created_url(),
            identifier: None,
        }
    }
}

fn default_created_url() -> String {
    "html_url|url".to_owned()
}

impl Pull {
    /// The tools a pull may call, each a read tool the registry checked: the list, the check of
    /// one missing issue, the read of a missing thread (issue #608), and the read of who the
    /// account is (spec 382 R-21).
    pub fn tools(&self) -> Vec<String> {
        std::iter::once(self.tool.clone())
            .chain(self.check_tool.clone())
            .chain(self.inbox_label.as_ref().and(self.body_tool.clone()))
            .chain(self.me.as_ref().map(|me| me.tool.clone()))
            .collect()
    }
}

/// `connector` with its implied features and preview servers for these switches (spec 232
/// R-32, R-36; #667): offered while their preview switch is on; otherwise gone, with
/// their scopes. An action that needs one stays, so `plan_only` still keeps it from the router
/// and the gate refuses it, but offers no default switch.
fn with_implied(mut connector: Connector, v0_3: bool) -> Connector {
    let mut dropped = Vec::new();
    // A server that waits for a preview switch stays, so a pull, an approval or an account
    // page that names it still resolves, but is not offered: the sheet has no switch for it, a
    // sign-in naming it is refused and nothing asks for its scopes (#667).
    for server in &mut connector.servers {
        server.offered = server.preview.allowed(v0_3);
        if !server.offered {
            dropped.push(server.id.clone());
            dropped.extend(
                server
                    .optional_scopes
                    .keys()
                    .map(|feature| format!("{}.{feature}", server.id)),
            );
        }
    }
    for server in &mut connector.servers {
        let implied = std::mem::take(&mut server.implied);
        for (feature, entry) in implied {
            if v0_3 {
                server.implied.insert(feature, entry);
            } else {
                server.optional_scopes.remove(&feature);
                server.off_by_default.retain(|f| *f != feature);
                dropped.push(format!("{}.{feature}", server.id));
            }
        }
    }
    for action in &mut connector.actions {
        if action.needs.as_ref().is_some_and(|n| dropped.contains(n)) {
            action.default_label = None;
        }
    }
    connector
}

impl Connector {
    pub fn server(&self, id: &str) -> Option<&Server> {
        self.servers.iter().find(|server| server.id == id)
    }

    /// The access for `tool`: the user's switch if there is one, else the default (R-5).
    /// A tool in `forbidden_tools` is always off, whatever the user switched.
    pub fn access(&self, tool: &str) -> ToolAccess {
        if self.forbidden_tools.iter().any(|p| glob(p, tool)) {
            return ToolAccess::Off;
        }
        let access = self
            .user_access(tool)
            .unwrap_or_else(|| self.default_access(tool));
        if access == ToolAccess::Read && !self.read_allowed(tool) {
            ToolAccess::Ask
        } else {
            access
        }
    }

    /// Whether `tool` may run without a preview: not a guarded tool that sends or posts
    /// (#380; CLAUDE.md, anything that sends or posts shows a preview and waits for Enter).
    pub fn read_allowed(&self, tool: &str) -> bool {
        !(self.guard_send_like && send_like(tool))
    }

    /// The preset's or custom server's default for `tool`: its lists, else off for a guarded
    /// tool that sends or posts, else `unlisted`. Never read where [`Self::read_allowed`] says
    /// no.
    pub fn default_access(&self, tool: &str) -> ToolAccess {
        let listed = self.tools.listed(tool).unwrap_or_else(|| {
            if self.guard_send_like && send_like(tool) {
                ToolAccess::Off
            } else {
                self.unlisted
            }
        });
        if listed == ToolAccess::Read && !self.read_allowed(tool) {
            ToolAccess::Ask
        } else {
            listed
        }
    }

    /// The user's switch for `tool`, if they set one. Exact names only; the strictest wins.
    pub fn user_access(&self, tool: &str) -> Option<ToolAccess> {
        let named = |list: &[String]| list.iter().any(|name| name == tool);
        let user = &self.user_tools;
        if named(&user.off) {
            Some(ToolAccess::Off)
        } else if named(&user.ask) {
            Some(ToolAccess::Ask)
        } else if named(&user.read) {
            Some(ToolAccess::Read)
        } else {
            None
        }
    }

    /// The allowlist for a job that asks for `tools`: every one must be a read tool (R-22,
    /// AC-10); otherwise the error names the first that is not.
    pub fn job_allowlist(&self, tools: &[String]) -> Result<Vec<String>, RegistryError> {
        for tool in tools {
            let access = self.access(tool);
            if access != ToolAccess::Read {
                return Err(RegistryError(format!(
                    "{}: a job may use read tools only, and {tool} is {}",
                    self.id,
                    match access {
                        ToolAccess::Ask => "ask before",
                        _ => "off",
                    }
                )));
            }
        }
        Ok(tools.to_vec())
    }
}

/// A preset file, as written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PresetFile {
    id: String,
    name: String,
    kind: Kind,
    #[serde(default)]
    tools_verified: bool,
    preview: Option<PreviewFile>,
    /// A discovered-oauth-mcp preset's pinned issuer (spec 382 R-4).
    issuer: Option<String>,
    unlisted: Option<Unlisted>,
    #[serde(default)]
    scope_covers: BTreeMap<String, Vec<String>>,
    device: Option<DeviceEndpoints>,
    auth_url: Option<String>,
    token_url: Option<String>,
    revoke_url: Option<String>,
    #[serde(default)]
    extra_auth_params: BTreeMap<String, String>,
    servers: Vec<ServerFile>,
    #[serde(default)]
    tools: ToolLists,
    #[serde(default)]
    pull: Vec<Pull>,
    #[serde(default)]
    forbidden_scopes: Vec<String>,
    setup: Option<Setup>,
    #[serde(default)]
    forbidden_tools: Vec<String>,
    #[serde(default)]
    actions: Vec<Action>,
}

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Kind {
    /// Remote MCP servers signed in with OAuth.
    OauthMcp,
    /// Remote MCP servers with no sign-in.
    Mcp,
    /// Remote MCP servers signed in with the device flow, or a pasted token (#339).
    DeviceMcp,
    /// Remote MCP servers signed in with OAuth whose endpoints are discovered at sign-in from a
    /// pinned issuer, with a client registered then (spec 382).
    DiscoveredOauthMcp,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ServerFile {
    id: String,
    url: String,
    #[serde(default)]
    scopes: Vec<String>,
    #[serde(default)]
    optional_scopes: BTreeMap<String, Vec<String>>,
    label: Option<String>,
    #[serde(default)]
    optional_labels: BTreeMap<String, String>,
    #[serde(default)]
    off_by_default: Vec<String>,
    #[serde(default)]
    implied: BTreeMap<String, Implied>,
    daily_units: Option<u32>,
    #[serde(default)]
    units: BTreeMap<String, u32>,
    preview: Option<String>,
    missing: Option<String>,
}

/// Words that make a tool name one that sends or posts, wherever they stand (#380).
const SEND_WORDS: &[&str] = &[
    "send",
    "reply",
    "respond",
    "forward",
    "post",
    "publish",
    "share",
    "invite",
    "broadcast",
    "notify",
    "tweet",
    "email",
];

/// Things a tool sends when it makes one (`create_message`, `add_comment`).
const SENT_THINGS: &[&str] = &["message", "comment", "mail", "reaction"];

/// Words that make one of [`SENT_THINGS`].
const MAKING_WORDS: &[&str] = &["create", "add", "new", "write", "compose", "submit", "make"];

/// First words of a tool that only reads (`get_post`, `list_messages`): never send-like.
const READING_WORDS: &[&str] = &[
    "get", "list", "search", "read", "fetch", "find", "query", "view", "describe", "count",
    "lookup", "show",
];

/// A tool name's words, lowercased: split on `_`, `-`, `.`, spaces and lower-to-upper case
/// changes (`postMessage` is `post`, `message`).
fn words(name: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut lower_before = false;
    for c in name.chars() {
        if !c.is_alphanumeric() {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
            lower_before = false;
            continue;
        }
        if c.is_uppercase() && lower_before && !current.is_empty() {
            words.push(std::mem::take(&mut current));
        }
        lower_before = c.is_lowercase() || c.is_ascii_digit();
        current.extend(c.to_lowercase());
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

/// Whether a tool's name says it sends or posts (#380): a sending word anywhere
/// (`slack_post_message`, `chat_reply`, `sendEmail`, `share-file`), or a making word with a
/// thing that is sent (`create_message`, `add_comment`), unless its first word only reads
/// (`get_post`, `list_messages`). Names only: a server's description is its own text.
pub fn send_like(tool: &str) -> bool {
    let words = words(tool);
    if words
        .first()
        .is_some_and(|w| READING_WORDS.contains(&w.as_str()))
    {
        return false;
    }
    let has = |list: &[&str]| words.iter().any(|w| list.contains(&w.as_str()));
    has(SEND_WORDS) || (has(MAKING_WORDS) && has(SENT_THINGS))
}

/// How a custom server signs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CustomAuth {
    Oauth,
    Bearer,
    None,
}

/// A custom MCP server from the config's `[[connectors.custom]]` (R-4). A bearer token or
/// client secret is entered in Settings and kept in the keychain; the file never holds one.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
// Strict, unlike the rest of config.toml (#327): a connector save rewrites the whole
// [connectors] block from these structs, so a key they do not know would be lost.
#[serde(deny_unknown_fields)]
pub struct CustomServer {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    pub auth: CustomAuth,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub auth_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revoke_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub client_id: Option<String>,
    #[serde(default)]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub scopes: Vec<String>,
    #[serde(default)]
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub extra_auth_params: BTreeMap<String, String>,
    #[serde(default)]
    #[serde(skip_serializing_if = "ToolLists::is_empty")]
    pub tools: ToolLists,
}

impl CustomServer {
    /// Checks the entry on its own; the config calls this when it loads.
    pub(crate) fn check(&self) -> Result<(), String> {
        check_id(&self.id)?;
        if self.name.trim().is_empty() {
            return Err(format!("{}: the name is empty", self.id));
        }
        match (&self.url, &self.command) {
            (Some(url), None) => check_url(url).map_err(|e| format!("{}: {e}", self.id))?,
            (None, Some(command)) if !command.trim().is_empty() => {}
            _ => {
                return Err(format!(
                    "{}: give a url or a command, not both and not neither",
                    self.id
                ));
            }
        }
        if self.auth == CustomAuth::Oauth {
            for (name, value) in [("auth_url", &self.auth_url), ("token_url", &self.token_url)] {
                match value {
                    Some(url) => check_url(url).map_err(|e| format!("{}: {name} {e}", self.id))?,
                    None => return Err(format!("{}: OAuth needs {name}", self.id)),
                }
            }
        }
        Ok(())
    }

    fn connector(&self) -> Connector {
        let transport = match (&self.url, &self.command) {
            (Some(url), _) => Transport::Http(url.clone()),
            (None, command) => Transport::Command {
                program: command.clone().unwrap_or_default(),
                args: self.args.clone(),
            },
        };
        let auth = match self.auth {
            CustomAuth::Oauth => Auth::OAuth(OAuthEndpoints {
                auth_url: self.auth_url.clone().unwrap_or_default(),
                token_url: self.token_url.clone().unwrap_or_default(),
                revoke_url: self.revoke_url.clone(),
                extra_auth_params: pairs(&self.extra_auth_params),
                client_id: self.client_id.clone(),
            }),
            CustomAuth::Bearer => Auth::Bearer,
            CustomAuth::None => Auth::None,
        };
        Connector {
            id: self.id.clone(),
            name: self.name.clone(),
            builtin: false,
            preview: Preview::None,
            tools_verified: false,
            auth,
            servers: vec![Server {
                id: self.id.clone(),
                transport,
                scopes: self.scopes.clone(),
                optional_scopes: BTreeMap::new(),
                label: None,
                optional_labels: BTreeMap::new(),
                off_by_default: Vec::new(),
                implied: BTreeMap::new(),
                daily_units: None,
                units: BTreeMap::new(),
                preview: Preview::None,
                offered: true,
                missing: None,
            }],
            tools: self.tools.clone(),
            unlisted: ToolAccess::Ask,
            guard_send_like: true,
            user_tools: ToolLists::default(),
            pulls: Vec::new(),
            forbidden_scopes: Vec::new(),
            scope_covers: BTreeMap::new(),
            setup: None,
            forbidden_tools: Vec::new(),
            actions: Vec::new(),
        }
    }
}

fn pairs(map: &BTreeMap<String, String>) -> Vec<(String, String)> {
    map.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
}

/// A connector id: lowercase letters, digits, `-` and `_`, starting with a letter. It names
/// the keychain items and the `hyperme://settings/connectors/<id>` link.
fn check_id(id: &str) -> Result<(), String> {
    let valid = id.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
    if valid {
        Ok(())
    } else {
        Err(format!(
            "id {id:?} must be lowercase letters, digits, - or _, starting with a letter"
        ))
    }
}

/// `https://`, or plain `http://` only to this Mac (a local server or a test).
fn check_url(url: &str) -> Result<(), String> {
    if url.starts_with("https://") {
        return Ok(());
    }
    if let Some(rest) = url.strip_prefix("http://") {
        let host = if rest.starts_with("[::1]") {
            "[::1]"
        } else {
            rest.split(['/', ':', '?']).next().unwrap_or_default()
        };
        if matches!(host, "127.0.0.1" | "localhost" | "[::1]") {
            return Ok(());
        }
    }
    Err(format!(
        "{url:?} must use https:// (plain http:// only to 127.0.0.1 or localhost)"
    ))
}

/// The first key-like key in a preset, which never holds a secret.
fn secret_key(table: &toml::Table, prefix: &str) -> Option<String> {
    table.iter().find_map(|(name, value)| {
        let key = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}.{name}")
        };
        if looks_like_secret(name) {
            return Some(key);
        }
        match value {
            toml::Value::Table(inner) => secret_key(inner, &key),
            toml::Value::Array(items) => items.iter().find_map(|item| match item {
                toml::Value::Table(inner) => secret_key(inner, &key),
                _ => None,
            }),
            _ => None,
        }
    })
}

/// Parses and checks one preset. `source` names it in errors.
fn parse_preset(text: &str, source: &str, builtin: bool) -> Result<Connector, RegistryError> {
    let fail = |message: String| RegistryError(format!("{source}: {message}"));
    let table: toml::Table = toml::from_str(text).map_err(|e| fail(e.to_string()))?;
    if let Some(key) = secret_key(&table, "") {
        return Err(fail(format!(
            "{key} looks like a secret; a preset never holds one, the keychain does"
        )));
    }
    // A preset ships inside HyperMe or comes from the user's own folder: an unknown key is a
    // mistake to fix, as before #327 made config.toml tolerant.
    let file: PresetFile = crate::config::from_toml_strict(text).map_err(fail)?;
    check_id(&file.id).map_err(fail)?;
    if file.name.trim().is_empty() {
        return Err(fail("the name is empty".to_owned()));
    }
    let auth = match file.kind {
        Kind::OauthMcp => {
            let mut urls = Vec::new();
            for (name, value) in [("auth_url", &file.auth_url), ("token_url", &file.token_url)] {
                let url = value
                    .clone()
                    .ok_or_else(|| fail(format!("an oauth-mcp preset needs {name}")))?;
                check_url(&url).map_err(|e| fail(format!("{name} {e}")))?;
                urls.push(url);
            }
            if let Some(url) = &file.revoke_url {
                check_url(url).map_err(|e| fail(format!("revoke_url {e}")))?;
            }
            let token_url = urls.pop().unwrap_or_default();
            let auth_url = urls.pop().unwrap_or_default();
            Auth::OAuth(OAuthEndpoints {
                auth_url,
                token_url,
                revoke_url: file.revoke_url.clone(),
                extra_auth_params: pairs(&file.extra_auth_params),
                client_id: None,
            })
        }
        Kind::Mcp => Auth::None,
        Kind::DeviceMcp => {
            let device = file
                .device
                .clone()
                .ok_or_else(|| fail("a device-mcp preset needs a [device] table".to_owned()))?;
            for (name, url) in [
                ("device_url", &device.device_url),
                ("token_url", &device.token_url),
                ("verification_page", &device.verification_page),
                ("token_page", &device.token_page),
                ("applications_page", &device.applications_page),
            ] {
                check_url(url).map_err(|e| fail(format!("device.{name} {e}")))?;
            }
            if device.client_id.trim().is_empty() {
                return Err(fail("device.client_id is empty".to_owned()));
            }
            Auth::Device(device)
        }
        Kind::DiscoveredOauthMcp => {
            let issuer = file
                .issuer
                .clone()
                .ok_or_else(|| fail("a discovered-oauth-mcp preset needs issuer".to_owned()))?;
            check_url(&issuer).map_err(|e| fail(format!("issuer {e}")))?;
            for (name, value) in [
                ("auth_url", &file.auth_url),
                ("token_url", &file.token_url),
                ("revoke_url", &file.revoke_url),
            ] {
                if value.is_some() {
                    return Err(fail(format!(
                        "{name}: a discovered-oauth-mcp preset finds its endpoints at sign-in"
                    )));
                }
            }
            Auth::Discovered { issuer }
        }
    };
    if file.device.is_some() && !matches!(file.kind, Kind::DeviceMcp) {
        return Err(fail("[device] is only for a device-mcp preset".to_owned()));
    }
    if file.issuer.is_some() && !matches!(file.kind, Kind::DiscoveredOauthMcp) {
        return Err(fail(
            "issuer is only for a discovered-oauth-mcp preset".to_owned(),
        ));
    }
    let preview = match &file.preview {
        Some(preview) => preview.level().map_err(fail)?,
        None => Preview::None,
    };
    let unlisted = match file.unlisted {
        Some(Unlisted::Off) => ToolAccess::Off,
        Some(Unlisted::Ask) | None => ToolAccess::Ask,
    };
    // The preset's default for a tool, as `Connector::default_access` gives it at run time.
    let access = |tool: &str| file.tools.listed(tool).unwrap_or(unlisted);
    if file.servers.is_empty() {
        return Err(fail("a preset needs at least one server".to_owned()));
    }
    let mut seen = HashSet::new();
    let mut servers = Vec::new();
    for server in file.servers {
        check_id(&server.id).map_err(|e| fail(format!("server {e}")))?;
        if !seen.insert(server.id.clone()) {
            return Err(fail(format!("server {:?} appears twice", server.id)));
        }
        check_url(&server.url).map_err(|e| fail(format!("server {}: url {e}", server.id)))?;
        let asks = server
            .scopes
            .iter()
            .chain(server.optional_scopes.values().flatten());
        for scope in asks {
            if file.forbidden_scopes.contains(scope) {
                return Err(fail(format!(
                    "server {} asks for {scope}, which forbidden_scopes rules out",
                    server.id
                )));
            }
        }
        for (feature, implied) in &server.implied {
            if !server.optional_scopes.contains_key(feature)
                || server.optional_labels.contains_key(feature)
            {
                return Err(fail(format!(
                    "server {}: implied {feature} needs optional scopes and no label",
                    server.id
                )));
            }
            if implied.preview != "v0_3" {
                return Err(fail(format!(
                    "server {}: implied {feature} waits for preview \"v0_3\"",
                    server.id
                )));
            }
        }
        let preview = match server.preview.as_deref() {
            None => Preview::None,
            Some("v0_3") => Preview::V0_3,
            Some(other) => {
                return Err(fail(format!(
                    "server {}: preview {other:?} must be \"v0_3\"",
                    server.id
                )));
            }
        };
        servers.push(Server {
            id: server.id,
            transport: Transport::Http(server.url),
            scopes: server.scopes,
            optional_scopes: server.optional_scopes,
            label: server.label,
            optional_labels: server.optional_labels,
            off_by_default: server.off_by_default,
            implied: server.implied,
            daily_units: server.daily_units,
            units: server.units,
            preview,
            offered: true,
            missing: server.missing,
        });
    }
    for action in &file.actions {
        if action.destination.args.is_empty() || action.destination.args.len() > 2 {
            return Err(fail(format!(
                "{}: destination.args takes one argument or two (owner/name)",
                action.tool
            )));
        }
        if action
            .mentions
            .as_deref()
            .is_some_and(|m| m.trim().is_empty())
        {
            return Err(fail(format!("{}: mentions must not be empty", action.tool)));
        }
        if let Some(similar) = &action.similar
            && access(&similar.tool) != ToolAccess::Read
        {
            // R-30: the search only reads.
            return Err(fail(format!(
                "{}: similar.tool {} is not a read tool",
                action.tool, similar.tool
            )));
        }
        // Settings calls it unasked, when the user opens the account page: a read tool only.
        if let Some(list) = &action.destination.list
            && access(&list.tool) != ToolAccess::Read
        {
            return Err(fail(format!(
                "destination.list.tool {} is not a read tool",
                list.tool
            )));
        }
    }
    for pull in &file.pull {
        if !seen.contains(&pull.server) {
            return Err(fail(format!(
                "a pull names server {:?}, which it has not",
                pull.server
            )));
        }
        if let Some(tool) = &pull.body_tool
            && access(tool) != ToolAccess::Read
        {
            return Err(fail(format!("body_tool {tool} is not a read tool")));
        }
        if let Some(thread) = &pull.thread {
            if pull.body_tool.is_none() {
                return Err(fail("a pull with a thread read needs body_tool".to_owned()));
            }
            if !thread.fields.contains_key("body") {
                return Err(fail("a thread read needs fields.body".to_owned()));
            }
        }
        if pull.into == "mail" {
            for field in ["id", "labels"] {
                if !pull.fields.contains_key(field) {
                    return Err(fail(format!("a pull into mail needs fields.{field}")));
                }
            }
        }
        if pull.into == "issues" {
            for field in ["id", "title"] {
                if !pull.fields.contains_key(field) {
                    return Err(fail(format!("a pull into issues needs fields.{field}")));
                }
            }
        }
        if let Some(tool) = &pull.check_tool
            && access(tool) != ToolAccess::Read
        {
            return Err(fail(format!("check_tool {tool} is not a read tool")));
        }
        if let Some(me) = &pull.me
            && access(&me.tool) != ToolAccess::Read
        {
            return Err(fail(format!("me.tool {} is not a read tool", me.tool)));
        }
        if pull.inbox_label.is_some() && pull.thread.is_none() {
            return Err(fail("inbox_label needs a thread read".to_owned()));
        }
        if pull.check_id.is_some() && pull.check_tool.is_none() {
            return Err(fail("check_id needs check_tool".to_owned()));
        }
        if pull.close_id.is_some() && pull.close_tool.is_none() {
            return Err(fail("close_id needs close_tool".to_owned()));
        }
        // Review of the slice 6 PR: `over` decides which states a missing issue's task is
        // dropped from, so it must name some, and it is read only by the cursor pages.
        if let Some(over) = &pull.over {
            if over.values.is_empty() {
                return Err(fail("over needs at least one value".to_owned()));
            }
            if pull.cursor.is_none() {
                return Err(fail("over needs cursor".to_owned()));
            }
        }
        if pull.cursor.is_some() && pull.page_arg.is_some() {
            return Err(fail(
                "a pull pages by cursor or by page_arg, not both".to_owned(),
            ));
        }
        if let Some(tool) = &pull.close_tool
            && access(tool) != ToolAccess::Ask
        {
            return Err(fail(format!(
                "close_tool {tool} must ask before it runs: it changes the source"
            )));
        }
        if pull.into == "events" {
            for field in ["id", "title", "start", "end"] {
                if !pull.fields.contains_key(field) {
                    return Err(fail(format!("a pull into events needs fields.{field}")));
                }
            }
        }
        if access(&pull.tool) != ToolAccess::Read {
            return Err(fail(format!(
                "a pull calls {}, which is not a read tool; pulls may only read",
                pull.tool
            )));
        }
    }
    Ok(Connector {
        id: file.id,
        name: file.name,
        builtin,
        preview,
        tools_verified: file.tools_verified,
        auth,
        servers,
        tools: file.tools,
        unlisted,
        guard_send_like: false,
        user_tools: ToolLists::default(),
        pulls: file.pull,
        forbidden_scopes: file.forbidden_scopes,
        scope_covers: file.scope_covers,
        setup: file.setup,
        forbidden_tools: file.forbidden_tools,
        actions: file.actions,
    })
}

/// Every connector the app knows: built-in presets, preset files, then custom servers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registry {
    /// Every connector loaded, in load order.
    all: Vec<Connector>,
    /// The ones shown: all but the 0.3 presets while `v0_3` is off.
    shown: Vec<Connector>,
    /// The 0.3 preview switch is on: 0.3 presets are shown (spec 382 R-1). Off until told.
    v0_3: bool,
}

impl Registry {
    /// Loads the built-in presets, every `*.toml` in `presets_dir` (by file name), and the
    /// config's custom servers. Any broken entry or repeated id fails the whole load, naming
    /// it, so nothing is half loaded.
    pub fn load(
        presets_dir: Option<&Path>,
        custom: &[CustomServer],
    ) -> Result<Registry, RegistryError> {
        let mut connectors = Vec::new();
        for (name, text) in BUILT_IN {
            connectors.push(parse_preset(text, &format!("built-in {name}"), true)?);
        }
        if let Some(dir) = presets_dir {
            let entries = std::fs::read_dir(dir)
                .map_err(|e| RegistryError(format!("{}: {e}", dir.display())))?;
            let mut files: Vec<_> = entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
                .collect();
            files.sort();
            for path in files {
                let source = path.display().to_string();
                let text = std::fs::read_to_string(&path)
                    .map_err(|e| RegistryError(format!("{source}: {e}")))?;
                connectors.push(parse_preset(&text, &source, false)?);
            }
        }
        for server in custom {
            server
                .check()
                .map_err(|e| RegistryError(format!("connectors.custom: {e}")))?;
            connectors.push(server.connector());
        }
        // A preset file or custom server the user made before a 0.3 preset shipped may use its
        // id ("linear"): the user's entry wins and the built-in preset is left out, so nothing
        // the user had stops loading (review of PR 423).
        let user_ids: HashSet<String> = connectors
            .iter()
            .filter(|c| !c.builtin)
            .map(|c| c.id.clone())
            .collect();
        connectors.retain(|c| {
            let replaced = c.builtin && c.preview == Preview::V0_3 && user_ids.contains(&c.id);
            if replaced {
                tracing::warn!(
                    "the built-in {} preset is not loaded: a preset file or custom server uses \
                     its id {:?}",
                    c.name,
                    c.id
                );
            }
            !replaced
        });
        let mut ids = HashSet::new();
        for connector in &connectors {
            if !ids.insert(connector.id.as_str()) {
                return Err(RegistryError(format!(
                    "the connector id {:?} is used twice; each preset and custom server needs \
                     its own",
                    connector.id
                )));
            }
        }
        Ok(Registry {
            all: connectors,
            shown: Vec::new(),
            v0_3: false,
        }
        .refreshed())
    }

    fn refreshed(mut self) -> Registry {
        let v0_3 = self.v0_3;
        self.shown = self
            .all
            .iter()
            .filter(|connector| v0_3 || connector.preview != Preview::V0_3)
            .cloned()
            .map(|connector| with_implied(connector, v0_3))
            .collect();
        self
    }

    /// Shows the 0.3 presets when `on` (spec 382 R-1). Ask it from the config's switch
    /// (`preview::v0_3`); a registry never told keeps them hidden.
    pub fn with_v0_3(mut self, on: bool) -> Registry {
        self.v0_3 = on;
        self.refreshed()
    }

    /// The connectors shown: every one, except the 0.3 presets while the 0.3 switch is off.
    pub fn connectors(&self) -> &[Connector] {
        &self.shown
    }

    /// Whether the registry was told the 0.3 switch is on.
    pub fn v0_3(&self) -> bool {
        self.v0_3
    }

    /// Whether any connector loaded uses `id`, shown or not: a new custom server must not take
    /// a hidden preset's id (review of PR 423).
    pub fn id_taken(&self, id: &str) -> bool {
        self.all.iter().any(|connector| connector.id == id)
    }

    /// Applies the user's tool switches from the config, by connector id. Switches for a
    /// connector that is not loaded are kept in the file but have no effect.
    pub fn with_user_tools(mut self, switches: &BTreeMap<String, ToolLists>) -> Registry {
        for connector in &mut self.all {
            if let Some(lists) = switches.get(&connector.id) {
                connector.user_tools = lists.clone();
            }
        }
        self.refreshed()
    }

    /// Drops every pull into `into` ("mail"), keeping the servers and their tools.
    pub fn without_pulls_into(mut self, into: &str) -> Registry {
        for connector in &mut self.all {
            connector.pulls.retain(|pull| pull.into != into);
        }
        self.refreshed()
    }

    pub fn get(&self, id: &str) -> Option<&Connector> {
        self.shown.iter().find(|connector| connector.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs_match_whole_names() {
        assert!(glob("trash_*", "trash_thread"));
        assert!(!glob("trash_*", "untrash_thread"));
        assert!(glob("mark_*_spam", "mark_thread_spam"));
        assert!(!glob("mark_*_spam", "mark_thread_spam_x"));
        assert!(glob("*", "anything"));
        assert!(glob("create_label", "create_label"));
        assert!(!glob("create_label", "create_labels"));
        assert!(glob("a*a", "aa"));
        assert!(!glob("a*a", "a"));
    }

    #[test]
    fn urls_need_https_except_to_this_mac() {
        assert!(check_url("https://example.com/mcp").is_ok());
        assert!(check_url("http://127.0.0.1:8080/mcp").is_ok());
        assert!(check_url("http://localhost/mcp").is_ok());
        assert!(check_url("http://[::1]:9/mcp").is_ok());
        assert!(check_url("http://example.com/mcp").is_err());
        assert!(check_url("http://127.0.0.1.example.com/mcp").is_err());
        assert!(check_url("ftp://example.com").is_err());
    }

    /// A small discovered-oauth-mcp preset with `extra` lines before its server.
    fn discovered(extra: &str) -> String {
        format!(
            "id = \"tracker\"\nname = \"Tracker\"\nkind = \"discovered-oauth-mcp\"\n{extra}\n\
             [[servers]]\nid = \"main\"\nurl = \"https://mcp.example.com/mcp\"\n\
             [tools]\nread = [\"list_items\", \"whoami\"]\nask = [\"save_item\"]\n"
        )
    }

    fn refused(text: &str) -> String {
        parse_preset(text, "test.toml", false).unwrap_err().0
    }

    /// Spec 382 R-3, R-4: a discovered sign-in pins an `https://` issuer and holds no endpoint;
    /// an issuer belongs to that kind only.
    #[test]
    fn a_discovered_preset_pins_its_issuer_and_nothing_else() {
        let ok = parse_preset(
            &discovered("issuer = \"https://mcp.example.com\""),
            "test.toml",
            false,
        )
        .unwrap();
        assert_eq!(
            ok.auth,
            Auth::Discovered {
                issuer: "https://mcp.example.com".to_owned()
            }
        );
        assert_eq!(ok.preview, Preview::None);
        assert_eq!(ok.unlisted, ToolAccess::Ask);

        assert!(refused(&discovered("")).contains("needs issuer"));
        assert!(refused(&discovered("issuer = \"http://evil.example\"")).contains("issuer"));
        for endpoint in ["auth_url", "token_url", "revoke_url"] {
            let text = discovered(&format!(
                "issuer = \"https://mcp.example.com\"\n{endpoint} = \"https://mcp.example.com/x\""
            ));
            assert!(refused(&text).contains(endpoint), "{endpoint}");
        }
        let elsewhere = discovered("issuer = \"https://mcp.example.com\"")
            .replace("discovered-oauth-mcp", "mcp");
        assert!(refused(&elsewhere).contains("issuer is only for"));
    }

    /// Spec 382 R-1, R-12: `preview` is true, "v0_2" (both now no switch) or "v0_3"; `unlisted` is ask or off, never
    /// read.
    #[test]
    fn preview_and_unlisted_take_known_values_only() {
        let with =
            |line: &str| discovered(&format!("issuer = \"https://mcp.example.com\"\n{line}"));
        let level = |line: &str| parse_preset(&with(line), "t", false).map(|c| c.preview);
        assert_eq!(level("preview = true"), Ok(Preview::None));
        assert_eq!(level("preview = false"), Ok(Preview::None));
        assert_eq!(level("preview = \"v0_2\""), Ok(Preview::None));
        assert_eq!(level("preview = \"v0_3\""), Ok(Preview::V0_3));
        assert!(refused(&with("preview = \"v0_4\"")).contains("v0_4"));

        // Review of PR 423: the load-time checks apply `unlisted` too, so a close tool no list
        // names is refused here rather than silently off at run time.
        let close = |unlisted: &str| {
            with(&format!(
                "unlisted = \"{unlisted}\"\n[[pull]]\nserver = \"main\"\ntool = \"list_items\"\n\
                 fields = {{ id = \"id\", title = \"title\" }}\ninto = \"issues\"\n\
                 close_tool = \"close_item\""
            ))
        };
        assert!(parse_preset(&close("ask"), "t", false).is_ok());
        assert!(refused(&close("off")).contains("close_tool close_item must ask"));

        let off = parse_preset(&with("unlisted = \"off\""), "t", false).unwrap();
        assert_eq!(off.default_access("anything_new"), ToolAccess::Off);
        assert_eq!(off.default_access("list_items"), ToolAccess::Read);
        assert!(parse_preset(&with("unlisted = \"read\""), "t", false).is_err());
    }

    /// Spec 382: the new pull and action keys are checked at load.
    #[test]
    fn new_pull_and_action_keys_are_checked() {
        let base = "issuer = \"https://mcp.example.com\"";
        let pull = |keys: &str| {
            discovered(&format!(
                "{base}\n[[pull]]\nserver = \"main\"\ntool = \"list_items\"\n\
                 fields = {{ id = \"id\", title = \"title\" }}\ninto = \"issues\"\n{keys}"
            ))
        };
        assert!(parse_preset(&pull(""), "t", false).is_ok());
        let me_write = pull("me = { tool = \"save_item\", path = \"id\" }");
        assert!(refused(&me_write).contains("me.tool save_item is not a read tool"));
        let me_read = pull("me = { tool = \"whoami\", path = \"id\" }");
        assert!(parse_preset(&me_read, "t", false).is_ok());
        assert!(refused(&pull("check_id = \"id\"")).contains("check_id needs check_tool"));
        assert!(refused(&pull("close_id = \"id\"")).contains("close_id needs close_tool"));
        let both =
            pull("page_arg = \"page\"\ncursor = { arg = \"c\", next = \"c\", more = \"more\" }");
        assert!(refused(&both).contains("not both"));
        // Review of the slice 6 PR: `over` names some values, and pages by cursor.
        let cursor = "cursor = { arg = \"c\", next = \"c\", more = \"more\" }";
        let over = |values: &str, cursor: &str| {
            pull(&format!(
                "over = {{ arg = \"state\", values = [{values}] }}\n{cursor}"
            ))
        };
        assert!(parse_preset(&over("\"open\"", cursor), "t", false).is_ok());
        assert!(refused(&over("", cursor)).contains("over needs at least one value"));
        assert!(refused(&over("\"open\"", "")).contains("over needs cursor"));

        let action = |destination: &str| {
            discovered(&format!(
                "{base}\n[[actions]]\ntool = \"save_item\"\ntitle = \"New\"\nenter = \"Make\"\n\
                 destination = {destination}\n"
            ))
        };
        assert!(
            parse_preset(
                &action("{ label = \"Team\", args = [\"team\"] }"),
                "t",
                false
            )
            .is_ok()
        );
        assert!(refused(&action("{ label = \"Team\", args = [] }")).contains("destination.args"));
        let three = action("{ label = \"X\", args = [\"a\", \"b\", \"c\"] }");
        assert!(refused(&three).contains("destination.args"));
    }

    /// Spec 382 R-30: a ticket action's similar-issues search must use a read tool.
    #[test]
    fn a_similar_search_must_read() {
        let base = "issuer = \"https://mcp.example.com\"";
        let action = |tool: &str| {
            discovered(&format!(
                "{base}\n[[actions]]\ntool = \"save_item\"\ntitle = \"New\"\nenter = \"Make\"\n\
                 ticket = true\n[actions.similar]\ntool = \"{tool}\"\nlist = \"items\"\n\
                 fields = {{ identifier = \"id\", title = \"title\", state = \"state\" }}\n\
                 open = [\"open\"]\n"
            ))
        };
        let ok = parse_preset(&action("list_items"), "t", false).unwrap();
        assert_eq!(ok.actions[0].similar.as_ref().unwrap().tool, "list_items");
        assert!(
            refused(&action("save_item")).contains("similar.tool save_item is not a read tool")
        );
    }
}
