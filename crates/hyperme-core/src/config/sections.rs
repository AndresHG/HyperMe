//! The config's sections: dictation, speech, cleanup, history, timing and tasks, with their
//! defaults and the values that take more than a plain type (hotkeys, retention, clock times).

use time::SignedDuration;

use super::*;
use crate::alerts::{MeetingAlerts, Rules};
use crate::commands::day::DayConfig;
use crate::commands::keywords::KeywordRow;

fn show_while_idle() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Dictation {
    /// R-8.
    pub hotkey: Hotkey,
    /// Spec 27, R-1 and R-26: held, it makes the dictation a command without saying the name.
    /// Optional and unset by default; Settings offers it in slice 5.
    #[serde(default, deserialize_with = "command_hotkey")]
    pub command_hotkey: Option<Hotkey>,
    /// Spec 391, R-6 (QS-4): pressed, it opens the quick sheet with the cursor in the ask box,
    /// or closes it. Unset means [`SHEET_HOTKEY`]; `"off"` is none.
    #[serde(default, deserialize_with = "sheet_hotkey")]
    pub sheet_hotkey: Option<SheetHotkey>,
    /// R-5: a shorter hold pastes nothing.
    pub min_hold_ms: u64,
    /// R-7.
    pub max_length_s: u64,
    /// #167: a key-down this soon after a tap locks recording (hands-free). Optional, so an
    /// older file still loads.
    #[serde(default = "default_double_tap_ms")]
    pub double_tap_ms: u64,
    /// R-13: fewer words than this skip cleanup.
    pub short_dictation_words: u32,
    /// R-32.
    pub sounds: bool,
    /// The bead at the bottom centre while idle (U-13, brought forward by the owner). Optional,
    /// so a config written before it existed still loads, with the bead on.
    #[serde(default = "show_while_idle")]
    pub show_while_idle: bool,
    /// Minutes of talking a day, for the cost estimates (U-11). Onboarding saves the user's
    /// choice here. Optional: an older file takes the default file's value.
    #[serde(default = "default_talking_minutes")]
    pub talking_minutes_per_day: u32,
    /// The user's terms, one per line.
    pub dictionary: Option<PathBuf>,
    /// Spec 93, R-5: up to this many entries the cleanup prompt carries them all; above it, only
    /// the ones relevant to the dictation. Optional: an older file takes the default.
    #[serde(default = "default_prompt_cap")]
    pub dictionary_prompt_cap: u32,
    /// #221, AC-7: mute the output while recording. Optional: an older file takes the default.
    #[serde(default = "yes")]
    pub mute_while_dictating: bool,
    /// #221, AC-2: preferred microphones by name, first first. Empty is the system default.
    #[serde(default)]
    pub microphones: Vec<String>,
    /// #645, AC-6: with a Bluetooth input as the system default and no microphone picked, listen
    /// with the Mac's own microphone. Optional: an older file takes the default, on.
    #[serde(default = "yes")]
    pub built_in_mic_with_bluetooth: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Speech {
    /// A provider in the catalogue whose protocol can fill the speech role.
    pub provider: String,
    pub model: String,
    /// The provider's endpoint, from the catalogue. A file written before the catalogue sets it
    /// here, and then it overrides the catalogue's (R-4).
    #[serde(default)]
    pub endpoint: String,
    /// Onboarding's "Get a key" page, from the catalogue unless an older file sets it.
    #[serde(default)]
    pub(super) key_url: Option<String>,
    /// Older files only: overrides the catalogue model's price (R-4).
    #[serde(default)]
    pub(super) price_per_hour_usd: Option<f64>,
    /// From the catalogue unless an older file sets it.
    #[serde(default)]
    pub(super) free_credit_usd: Option<f64>,
    /// Opened when the main provider fails (R-25, R-26). Settings saves it only after its Test
    /// passes (R-24a).
    #[serde(default)]
    pub fallback: Option<FallbackChoice>,
    /// Issue 1025: Speechmatics is told to expect English and Spanish (`language_hints`),
    /// main and fallback alike. Optional: an older file takes the default, on.
    #[serde(default = "yes")]
    pub english_and_spanish_only: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Cleanup {
    /// A provider in the catalogue whose protocol can fill the cleanup role. Labels the keychain
    /// entry and error messages (R-21).
    pub provider: String,
    pub model: String,
    /// Base URL of an OpenAI-compatible chat completions API, from the catalogue. A file written
    /// before the catalogue sets it here, and then it overrides the catalogue's (R-4).
    #[serde(default)]
    pub endpoint: String,
    /// Sent as `reasoning_effort`; `off` leaves the field out.
    pub reasoning_effort: String,
    /// How much the model may change the transcript (P2-2). Optional: an older file takes the
    /// default file's level.
    #[serde(default = "default_cleanup_level")]
    pub level: CleanupLevel,
    /// A named prompt version that replaces the level's prompt, for experiments. A file written
    /// before levels has `prompt = "v4"`, the old default, with no level; that is read as no
    /// override, so it gets the default level.
    #[serde(default)]
    pub prompt: Option<String>,
    /// R-12: after this, the raw transcript is pasted.
    pub deadline_ms: u64,
    /// Onboarding's "Get a key" page, from the catalogue unless an older file sets it.
    #[serde(default)]
    pub(super) key_url: Option<String>,
    /// Older files only: override the catalogue model's prices (R-4).
    #[serde(default)]
    pub(super) price_input_per_million_usd: Option<f64>,
    #[serde(default)]
    pub(super) price_output_per_million_usd: Option<f64>,
    /// What an hour of talking sends to cleanup, for the estimate. Optional: an older file
    /// takes the default file's values, so no estimate is ever written in code.
    #[serde(default)]
    pub(super) estimate_dictations_per_hour: Option<f64>,
    #[serde(default)]
    pub(super) estimate_input_tokens: Option<f64>,
    #[serde(default)]
    pub(super) estimate_output_tokens: Option<f64>,
    /// Tried when the main provider fails before the deadline (R-24). Settings saves it only
    /// after its Test passes (R-24a).
    #[serde(default)]
    pub fallback: Option<FallbackChoice>,
}

/// One provider dictation may send to (R-29), for the Privacy section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct Destination {
    pub role: Role,
    /// As people write it: "Speechmatics".
    pub name: String,
    pub model: String,
    /// The main provider's name, when this is its fallback.
    pub fallback_for: Option<String>,
    /// A server on this Mac: nothing leaves it.
    pub on_this_mac: bool,
}

/// A role's fallback: `fallback = { provider = "openai", model = "gpt-6-luna" }` (R-3).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct FallbackChoice {
    pub provider: String,
    pub model: String,
}

impl Speech {
    /// The provider's "Get a key" page, or empty when it has none.
    pub fn key_url(&self) -> String {
        self.key_url.clone().unwrap_or_default()
    }
    /// Credit new accounts get, or 0.
    pub fn free_credit_usd(&self) -> f64 {
        self.free_credit_usd.unwrap_or_default()
    }
}

impl Cleanup {
    /// The provider's "Get a key" page, or empty when it has none.
    pub fn key_url(&self) -> String {
        self.key_url.clone().unwrap_or_default()
    }
    pub fn estimate_dictations_per_hour(&self) -> f64 {
        or_default!(self, cleanup, estimate_dictations_per_hour)
    }
    pub fn estimate_input_tokens(&self) -> f64 {
        or_default!(self, cleanup, estimate_input_tokens)
    }
    pub fn estimate_output_tokens(&self) -> f64 {
        or_default!(self, cleanup, estimate_output_tokens)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct History {
    /// R-18.
    pub enabled: bool,
    pub retention_days: Retention,
    pub size_limit_mb: u64,
    /// Spec 182, R-9a (TS-1): keep each dictation's timing trace, numbers only, even with
    /// history off. A file written before traces has no such key: on.
    #[serde(default = "keep_traces_default")]
    pub keep_traces: bool,
    /// Spec 271, R-19 (CH-5): Chat's own **Keep chats**. A file written before Chat has no such
    /// key: on, as history is by default.
    #[serde(default = "keep_traces_default")]
    pub keep_chats: bool,
    /// Spec 271, R-19: the days a thread is kept, or "unlimited"; 30 for an older file.
    #[serde(default = "chats_retention_default")]
    pub chats_retention_days: Retention,
    /// Spec 235, R-4 (IN-2): **Keep usage stats**, Insights' daily totals, numbers and app names
    /// only, even with history off. A file written before Insights has no such key: on.
    #[serde(default = "keep_traces_default")]
    pub keep_usage: bool,
}

fn keep_traces_default() -> bool {
    true
}

fn chats_retention_default() -> Retention {
    Retention::Days(30)
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Timing {
    /// R-30: one line of stage timings per dictation, numbers only.
    pub log: bool,
}

/// `[preview]`: retired. The 0.2 switch was removed on 4 December 2026 (#497) and the 0.3 switch
/// on 8 December 2026 (#675): 0.3 is the default. Both lines are still read, so a file that has
/// them loads without an unknown-key note (and `v0_2` is not refused as a near miss of `v0_3`),
/// and never used (AC-2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Preview {
    #[serde(default, rename = "v0_2")]
    _retired_v0_2: Option<bool>,
    #[serde(default, rename = "v0_3")]
    _retired_v0_3: Option<bool>,
}

/// `[meetings]` (specs/1293-meetings).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Meetings {
    /// Who cleans a meeting's text and writes its notes (R-27).
    pub cleanup: MeetingCleanup,
    /// When a meeting's sound is deleted (R-40): `until-notes`, `7-days` or `30-days`.
    pub keep_sound: KeepSound,
    /// "Make the notes when a meeting ends" (R-55): where the switch of a new meeting starts.
    pub make_notes: bool,
    /// "Transcribe?" comes by itself for a call in Chrome, and in Brave (R-46).
    pub ask_in_chrome: bool,
    pub ask_in_brave: bool,
}

impl Default for Meetings {
    /// Cleanup is off until the card names the service that reads (R-20, slice 2-6), whatever
    /// comes after.
    fn default() -> Self {
        Meetings {
            cleanup: MeetingCleanup::Off,
            keep_sound: KeepSound::default(),
            make_notes: true,
            ask_in_chrome: true,
            ask_in_brave: true,
        }
    }
}

/// Voice edits of the selection (specs/151-voice-edits, design.md, "Config"). The name that
/// starts an edit is the router's (spec 27, R-4), so there is no prefix list here.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Edit {
    /// The edit prompt version (`edit-v1`).
    pub prompt: String,
    /// R-10: a longer selection is never sent.
    pub max_words: u64,
    /// R-24: the deadline is `deadline_ms` plus `deadline_ms_per_100_words` for each 100 words
    /// of selection, at most `deadline_max_ms`.
    pub deadline_ms: u64,
    pub deadline_ms_per_100_words: u64,
    pub deadline_max_ms: u64,
    /// R-7: how long the copy fallback waits for the clipboard to change.
    pub copy_wait_ms: u64,
    /// First words that make a "Hyper, …" with nothing selected read as an edit, so the pill
    /// says "Select text first" instead of pasting it (spec 151 R-4; interim until spec 27's
    /// command path, coordinator, 29 November 2026). Folded: lower case, no accents.
    #[serde(default = "default_edit_verbs")]
    pub verbs: Vec<String>,
}

fn default_edit_verbs() -> Vec<String> {
    defaults().edit.verbs.clone()
}

pub(super) fn default_edit() -> Edit {
    defaults().edit.clone()
}

/// The task list's day, workdays and stale mark, and the morning card's times
/// (specs/92-daily-tasks). Times are "HH:MM"; weekdays are `mon` to `sun`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Tasks {
    pub day_start: String,
    pub workdays: Vec<String>,
    pub stale_after: u32,
    pub morning_from: String,
    pub morning_latest: String,
}

/// `[alerts]`: what Settings' Alerts group sets (specs/1291-alerts, R-62). A value it cannot read
/// counts as its default, alone: refusing the file, as every other section does, would turn off
/// daily tasks and with them every alert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(from = "AlertValues")]
pub struct Alerts {
    pub rules: Rules,
    /// What a day with no hour means ([`DayRules::no_hour`]).
    pub no_hour: Time,
}

#[derive(Deserialize)]
struct AlertValues {
    todos: Option<toml::Value>,
    meetings: Option<toml::Value>,
    no_hour: Option<toml::Value>,
}

/// The word that turns off a row of `[alerts]`.
const ALERTS_OFF: &str = "off";
/// The minutes Settings offers before a to-do's time; 0 is at the time.
const TODO_MINUTES: [i64; 5] = [0, 5, 10, 15, 30];

impl Default for Alerts {
    fn default() -> Self {
        Alerts {
            rules: Rules::default(),
            no_hour: DayRules::default().no_hour,
        }
    }
}

impl From<AlertValues> for Alerts {
    fn from(values: AlertValues) -> Self {
        let Alerts { rules, no_hour } = Alerts::default();
        let (todos, meetings) = (values.todos.as_ref(), values.meetings.as_ref());
        Alerts {
            rules: Rules {
                todos: todos.and_then(todos_value).unwrap_or(rules.todos),
                meetings: meetings.and_then(meetings_value).unwrap_or(rules.meetings),
            },
            no_hour: (values.no_hour.as_ref())
                .and_then(no_hour_value)
                .unwrap_or(no_hour),
        }
    }
}

/// `todos` as read, `None` when it cannot be; `Some(None)` is off.
fn todos_value(value: &toml::Value) -> Option<Option<SignedDuration>> {
    match value {
        toml::Value::Integer(minutes) if TODO_MINUTES.contains(minutes) => {
            Some(Some(SignedDuration::minutes(*minutes)))
        }
        toml::Value::String(word) if word == ALERTS_OFF => Some(None),
        _ => None,
    }
}

fn meetings_value(value: &toml::Value) -> Option<MeetingAlerts> {
    match value.as_str()? {
        "calendar" => Some(MeetingAlerts::Calendar),
        "join" => Some(MeetingAlerts::JoinOnly),
        ALERTS_OFF => Some(MeetingAlerts::Off),
        _ => None,
    }
}

fn no_hour_value(value: &toml::Value) -> Option<Time> {
    clock_time(value.as_str()?)
}

impl Alerts {
    /// The keys of this `[alerts]` table whose value cannot be read, for a warning.
    pub(super) fn unread(table: &toml::Table) -> Vec<&str> {
        table
            .iter()
            .filter(|(key, value)| match key.as_str() {
                "todos" => todos_value(value).is_none(),
                "meetings" => meetings_value(value).is_none(),
                "no_hour" => no_hour_value(value).is_none(),
                _ => false,
            })
            .map(|(key, _)| key.as_str())
            .collect()
    }

    /// `todos` as the file writes it: "10", "0" or "off".
    pub fn todos_text(&self) -> String {
        match self.rules.todos {
            Some(lead) => lead.whole_minutes().to_string(),
            None => ALERTS_OFF.to_owned(),
        }
    }

    /// `meetings` as the file writes it.
    pub fn meetings_text(&self) -> &'static str {
        match self.rules.meetings {
            MeetingAlerts::Calendar => "calendar",
            MeetingAlerts::JoinOnly => "join",
            MeetingAlerts::Off => ALERTS_OFF,
        }
    }

    /// `no_hour` as the file writes it: "09:00".
    pub fn no_hour_text(&self) -> String {
        format!("{:02}:{:02}", self.no_hour.hour(), self.no_hour.minute())
    }
}

/// `[answers]`: Chat's deadline (specs/271-chat, R-24). Its model is the chat task's
/// ([`Config::task`], spec 560).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Answers {
    /// An older file's answers model, read only to move it to `[models]` (spec 560, R-32).
    #[serde(default)]
    pub(super) provider: Option<String>,
    #[serde(default)]
    pub(super) model: Option<String>,
    #[serde(default)]
    pub(super) endpoint: Option<String>,
    #[serde(default)]
    pub(super) reasoning_effort: Option<String>,
    /// From key release to the first word (R-24). 1000 to 30000.
    pub deadline_ms: u64,
}

pub(super) fn default_answers() -> Answers {
    defaults().answers.clone()
}

/// `[deep_runs]`: deep tasks, run in the user's own Claude Code (spec 507, section 9).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DeepRuns {
    /// Off unless the user turns it on (R-1).
    pub enabled: bool,
    /// Claude Code's program, when it is in none of the known install folders (R-11).
    pub claude_path: Option<String>,
    pub projects: Vec<DeepProject>,
}

impl DeepRuns {
    /// The projects a run may start in: none while the switch is off.
    pub fn usable(&self) -> &[DeepProject] {
        if self.enabled { &self.projects } else { &[] }
    }
}

/// One of the user's projects, written by hand in the trial.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeepProject {
    pub name: String,
    /// The agent works in the first and may read them all. `~/` is the home folder.
    pub folders: Vec<String>,
    #[serde(default = "claude_code")]
    pub agent: String,
    /// A name Claude Code understands.
    #[serde(default = "sonnet")]
    pub model: String,
    /// Files that name the user's MCP servers. HyperMe never opens them (R-9a).
    #[serde(default = "claude_json")]
    pub mcp_config: Vec<String>,
    /// Which of those servers is which connector HyperMe knows: `mail = "google"` (R-14).
    #[serde(default)]
    pub presets: BTreeMap<String, String>,
    /// More file names the agent may not read (R-15).
    #[serde(default)]
    pub secret_patterns: Vec<String>,
    #[serde(default = "one_dollar")]
    pub budget_usd: f64,
    #[serde(default = "forty")]
    pub max_turns: u32,
    #[serde(default = "ten")]
    pub time_limit_min: u32,
    /// Leaves the run's own thread in Claude Code (R-39).
    #[serde(default = "yes")]
    pub keep_thread: bool,
}

/// The one agent of the trial (R-2).
pub(super) const CLAUDE_CODE: &str = "claude-code";
/// The most projects the start card lists (R-4a).
pub const MOST_PROJECTS: usize = 4;

fn claude_code() -> String {
    CLAUDE_CODE.to_owned()
}
fn sonnet() -> String {
    "sonnet".to_owned()
}
fn claude_json() -> Vec<String> {
    vec!["~/.claude.json".to_owned()]
}
fn one_dollar() -> f64 {
    1.0
}
fn forty() -> u32 {
    40
}
fn ten() -> u32 {
    10
}
fn yes() -> bool {
    true
}

/// A job that asks a language model something (spec 560, "Words used here"). Speech and
/// cleanup are not tasks. A new task is one more variant here, and one more line in each
/// `match` below: the config check, the resolver and Settings read this list (R-22).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Task {
    /// Stage 3 of a voice command: the tool call that fills its fields.
    Commands,
    /// Chat, the quick sheet's ask box and spoken questions.
    Chat,
    /// Mail drafts and summaries of mail (Q-4).
    Email,
    /// The notes of a meeting. With no model of its own it takes cleanup's, not the default of
    /// the others (spec 1293, R-27).
    MeetingNotes,
    /// Hyper's agent (spec 922, R-45). Not in [`Task::ALL`]: unlike the others it never uses the
    /// default model, so it has a model only when `[models.agent]` names one ([`Config::agent`]).
    Agent,
}

impl Task {
    pub const ALL: [Task; 4] = [Task::Commands, Task::Chat, Task::Email, Task::MeetingNotes];

    /// Its override's name under `[models]`.
    pub fn key(self) -> &'static str {
        match self {
            Task::Commands => "commands",
            Task::Chat => "chat",
            Task::Email => "email",
            Task::MeetingNotes => "meeting_notes",
            Task::Agent => "agent",
        }
    }

    /// The words Settings shows.
    pub fn label(self) -> &'static str {
        match self {
            Task::Commands => "Voice commands",
            Task::Chat => "Chat and questions",
            Task::Email => "Email",
            Task::MeetingNotes => "Meeting notes",
            Task::Agent => "Let Hyper work things out",
        }
    }

    /// Its override's section, as `models.chat`.
    pub fn section(self) -> String {
        format!("{MODELS}.{}", self.key())
    }
}

/// The `[models]` section, and the key of its default under it (spec 560, R-20).
pub const MODELS: &str = "models";
pub const DEFAULT_MODEL: &str = "default";

/// `[models.default]` or a task's override (R-20, R-21). Every key is optional in the file, so
/// the config check can name what is missing (R-21a).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct TaskModel {
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    /// Another endpoint for this provider; the catalogue's when unset.
    #[serde(default)]
    pub endpoint: Option<String>,
    /// A shared word ([`REASONING_LEVELS`]); unset sends no reasoning field (R-11c).
    #[serde(default)]
    pub reasoning: Option<String>,
}

/// The provider, model, endpoint and reasoning level a task uses (R-20 to R-21c).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedTask {
    pub provider: String,
    pub model: String,
    /// The base URL: the section's own, else the provider's catalogue endpoint.
    pub endpoint: String,
    /// A shared word, or `None` for no reasoning field at all (R-11c).
    pub reasoning: Option<String>,
    /// The section it comes from, as `models.default`, for messages.
    pub section: String,
}

/// The model Hyper's agent runs on (spec 922, R-7, R-45, R-47).
#[derive(Debug, Clone, PartialEq)]
pub struct AgentModel {
    pub task: ResolvedTask,
    pub prices: crate::cost::TokenPrices,
}

/// "Let Hyper work things out" in Settings and Privacy (spec 922, R-4, R-7, R-18): who gets what
/// Hyper reads, and why the switch would do nothing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct AgentView {
    /// As people write it: "Anthropic". Empty, as `model` is, when nothing can reach one: no fit
    /// model is set, or its provider has no key.
    pub provider_name: String,
    pub model: String,
    /// A server on this Mac: nothing leaves it.
    pub on_this_mac: bool,
    /// Why a new request does not reach it; none when it does.
    pub why_not: Option<String>,
}

/// `[commands]`: voice commands (specs/27-voice-commands).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Commands {
    /// An older file's Commands model, read only to move it to `[models]` (spec 560, R-32).
    /// Stage 3's model is the commands task's ([`Config::task`]).
    #[serde(default)]
    pub(super) provider: Option<String>,
    #[serde(default)]
    pub(super) model: Option<String>,
    #[serde(default)]
    pub(super) endpoint: Option<String>,
    #[serde(default)]
    pub(super) reasoning_effort: Option<String>,
    /// From key release to the card (R-20). 500 to 20000.
    #[serde(default = "default_commands_deadline")]
    pub deadline_ms: u64,
    /// Built-in tools turned off in Settings (R-27): commands never offer them. A connector's
    /// tools have their own switches, on the connector's page.
    #[serde(default)]
    pub off: Vec<String>,
    /// "Let Hyper work things out" (spec 922, R-48): a request no command fits may go to the
    /// agent. Off by default.
    #[serde(default)]
    pub work_it_out: bool,
    /// Stage 1's keyword table (R-8), in English and Spanish.
    #[serde(default = "default_keywords")]
    pub keywords: Vec<KeywordRow>,
    /// The day rows (R-8b; spec 271, R-6 and R-15). A file without them gets the defaults.
    #[serde(default = "default_day")]
    pub day: DayConfig,
}

fn default_day() -> DayConfig {
    defaults().commands.day.clone()
}

fn default_commands_deadline() -> u64 {
    defaults().commands.deadline_ms
}

fn default_keywords() -> Vec<KeywordRow> {
    defaults().commands.keywords.clone()
}

fn default_double_tap_ms() -> u64 {
    defaults().dictation.double_tap_ms
}

/// How much the cleanup model may change the transcript (P2-2). None of them rephrase,
/// translate or answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CleanupLevel {
    /// No model call: the transcript after dictionary substitution, as a short dictation.
    None,
    /// Fillers, punctuation, capitals and clear mishearings; every other word kept.
    Light,
    /// Light, plus repetitions, false starts, small grammar slips and spoken formatting.
    Medium,
}

fn default_cleanup_level() -> CleanupLevel {
    defaults().cleanup.level
}

fn default_talking_minutes() -> u32 {
    defaults().dictation.talking_minutes_per_day
}

fn default_prompt_cap() -> u32 {
    defaults().dictation.dictionary_prompt_cap
}

pub(super) fn default_tasks() -> Tasks {
    defaults().tasks.clone()
}

pub(super) fn default_commands() -> Commands {
    defaults().commands.clone()
}

/// "HH:MM", 00:00 to 23:59.
pub(super) fn clock_time(text: &str) -> Option<Time> {
    let (h, m) = text.trim().split_once(':')?;
    if h.len() != 2 || m.len() != 2 {
        return None;
    }
    Time::from_hms(h.parse().ok()?, m.parse().ok()?, 0).ok()
}

pub(super) fn weekday(name: &str) -> Option<Weekday> {
    Some(match name.trim().to_lowercase().as_str() {
        "mon" => Weekday::Monday,
        "tue" => Weekday::Tuesday,
        "wed" => Weekday::Wednesday,
        "thu" => Weekday::Thursday,
        "fri" => Weekday::Friday,
        "sat" => Weekday::Saturday,
        "sun" => Weekday::Sunday,
        _ => return None,
    })
}

impl Tasks {
    /// The day start, workdays and stale threshold. A value the file got wrong (validation
    /// refuses it, so only a hand-built config) falls back to the default.
    pub fn day_rules(&self) -> DayRules {
        let fallback = DayRules::default();
        let mut workdays = WeekdaySet::EMPTY;
        for name in &self.workdays {
            if let Some(day) = weekday(name) {
                workdays.insert(day);
            }
        }
        DayRules {
            day_start: clock_time(&self.day_start).unwrap_or(fallback.day_start),
            workdays: if workdays.is_empty() {
                fallback.workdays
            } else {
                workdays
            },
            stale_after: self.stale_after,
            ..fallback
        }
    }

    /// The morning card's schedule (R-15, R-16).
    pub fn morning(&self) -> Schedule {
        let at = |text: &str, h, m| {
            clock_time(text).unwrap_or(Time::from_hms(h, m, 0).expect("a valid time"))
        };
        Schedule::OnPresenceAfter {
            from: at(&self.morning_from, 6, 0),
            latest: at(&self.morning_latest, 9, 30),
            weekdays: self.day_rules().workdays,
        }
    }
}

/// How long history keeps a dictation (R-18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "RetentionValue")]
pub enum Retention {
    Days(u32),
    Unlimited,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RetentionValue {
    Days(u32),
    Word(String),
}

impl TryFrom<RetentionValue> for Retention {
    type Error = String;

    fn try_from(value: RetentionValue) -> Result<Self, String> {
        match value {
            RetentionValue::Days(days) => Ok(Retention::Days(days)),
            RetentionValue::Word(word) if word == "unlimited" => Ok(Retention::Unlimited),
            RetentionValue::Word(word) => Err(format!(
                "history.retention_days is {word:?}: write a number of days or \"unlimited\""
            )),
        }
    }
}

/// The dictation hotkey (R-8).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub enum Hotkey {
    /// Hold Fn (Globe), the default.
    Fn,
    RightOption,
    /// One or more modifiers and one other key, such as `ctrl+option+space`. The key is
    /// lowercase; the modifiers are sorted, so `option+ctrl+space` is the same chord.
    Chord {
        modifiers: Vec<Modifier>,
        key: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Modifier {
    Cmd,
    Ctrl,
    Option,
    Shift,
    Fn,
}

impl TryFrom<String> for Hotkey {
    type Error = String;

    fn try_from(value: String) -> Result<Self, String> {
        Hotkey::parse(&value, "dictation.hotkey")
    }
}

/// `dictation.command_hotkey`: a hotkey whose errors name its own key. Not `command_key`:
/// a name ending in `_key` reads as a secret to the config check.
fn command_hotkey<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Hotkey>, D::Error> {
    Option::<String>::deserialize(d)?
        .map(|value| Hotkey::parse(&value, "dictation.command_hotkey"))
        .transpose()
        .map_err(serde::de::Error::custom)
}

/// The quick-sheet shortcut the user set (spec 391, R-6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SheetHotkey {
    /// `"off"`: no shortcut.
    Off,
    Key(Hotkey),
}

/// The word that turns the quick-sheet shortcut off.
pub const SHEET_HOTKEY_OFF: &str = "off";

/// `dictation.sheet_hotkey`: `"off"`, or a hotkey whose errors name its own key.
fn sheet_hotkey<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<SheetHotkey>, D::Error> {
    Option::<String>::deserialize(d)?
        .map(|value| {
            if value.trim().eq_ignore_ascii_case(SHEET_HOTKEY_OFF) {
                Ok(SheetHotkey::Off)
            } else {
                Hotkey::parse(&value, "dictation.sheet_hotkey").map(SheetHotkey::Key)
            }
        })
        .transpose()
        .map_err(serde::de::Error::custom)
}

/// The quick-sheet shortcut when none is set: ⌥Space (spec 391, QS-4 as changed by the owner on
/// 4 December 2026: ⌃⌥Space is macOS's "Select next source in Input menu").
pub const SHEET_HOTKEY: &str = "option+space";

impl Dictation {
    /// The quick-sheet shortcut in use: the one set, else [`SHEET_HOTKEY`]; `None` when it is
    /// turned off (spec 391, R-6).
    pub fn sheet_shortcut(&self) -> Option<Hotkey> {
        match &self.sheet_hotkey {
            Some(SheetHotkey::Off) => None,
            Some(SheetHotkey::Key(key)) => Some(key.clone()),
            None => Some(
                Hotkey::parse(SHEET_HOTKEY, "dictation.sheet_hotkey").expect("the default parses"),
            ),
        }
    }

    /// Why the quick-sheet shortcut in use cannot be listened to, if it cannot: it shares a key
    /// with the dictation key or the command key, so both would start (spec 391, AC-17). A set
    /// shortcut never clashes (the config check refuses it); the default can, with Right
    /// Option as the dictation key, and is then left unheard until another is chosen.
    pub fn sheet_shortcut_clash(&self) -> Option<&'static str> {
        let shortcut = self.sheet_shortcut()?;
        if validate::hotkeys_overlap(&shortcut, &self.hotkey) {
            Some("dictation key")
        } else if self
            .command_hotkey
            .as_ref()
            .is_some_and(|command| validate::hotkeys_overlap(&shortcut, command))
        {
            Some("command key")
        } else {
            None
        }
    }
}

impl Hotkey {
    /// Reads a hotkey written as in the config; errors name `field`.
    fn parse(value: &str, field: &str) -> Result<Self, String> {
        let invalid = |why: &str| {
            format!(
                "{field} is {value:?}: {why}. Write \"fn\", \"right_option\" or a chord \
                 such as \"ctrl+option+space\""
            )
        };
        let lower = value.trim().to_lowercase();
        match lower.as_str() {
            "fn" => return Ok(Hotkey::Fn),
            "right_option" => return Ok(Hotkey::RightOption),
            _ => {}
        }
        let parts: Vec<&str> = lower.split('+').map(str::trim).collect();
        let Some((key, modifiers)) = parts.split_last() else {
            return Err(invalid("it is empty"));
        };
        if modifiers.is_empty() {
            return Err(invalid("a chord needs at least one modifier"));
        }
        let mut seen = Vec::with_capacity(modifiers.len());
        for name in modifiers {
            let modifier = Modifier::named(name).ok_or_else(|| {
                invalid(&format!("{name:?} is not cmd, ctrl, option, shift or fn"))
            })?;
            if seen.contains(&modifier) {
                return Err(invalid(&format!("{name:?} appears twice")));
            }
            seen.push(modifier);
        }
        if key.is_empty() {
            return Err(invalid("the chord has no key after its modifiers"));
        }
        if Modifier::named(key).is_some() {
            return Err(invalid("the chord ends in a modifier, not a key"));
        }
        seen.sort();
        Ok(Hotkey::Chord {
            modifiers: seen,
            key: (*key).to_owned(),
        })
    }
}

impl Modifier {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "cmd" => Modifier::Cmd,
            "ctrl" => Modifier::Ctrl,
            "option" => Modifier::Option,
            "shift" => Modifier::Shift,
            "fn" => Modifier::Fn,
            _ => return None,
        })
    }
}
