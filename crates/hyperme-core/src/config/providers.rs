//! The provider catalogue: what each provider is (protocol, endpoint, key page, models and
//! prices), the built-in `default-providers.toml`, and the roles a provider can fill
//! (specs/96-provider-settings, R-1 to R-5).

use super::*;

/// The built-in provider catalogue (R-1). Entries in the user's file add to it or replace an
/// entry of the same name.
pub const DEFAULT_PROVIDERS: &str = include_str!("default-providers.toml");

/// How the app talks to a provider. The code knows protocols, not providers (R-2, D-7): adding
/// a provider that speaks one of these is a catalogue entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Protocol {
    /// Speechmatics' real-time WebSocket API.
    SpeechmaticsRt,
    /// An OpenAI-compatible `/chat/completions` API.
    OpenaiChat,
    /// OpenAI's Realtime API in a transcription session (slice 8).
    OpenaiRealtime,
    /// OpenAI's Responses API: the only OpenAI API that calls tools with reasoning on (issue
    /// #547; spec 560, R-5).
    OpenaiResponses,
    /// Anthropic's Messages API, which carries Claude's thinking (issue #547; spec 560, R-5).
    AnthropicMessages,
    /// AssemblyAI's v3 streaming WebSocket API (#1043).
    AssemblyaiRt,
}

impl Protocol {
    pub const ALL: [Protocol; 6] = [
        Protocol::SpeechmaticsRt,
        Protocol::OpenaiChat,
        Protocol::OpenaiRealtime,
        Protocol::OpenaiResponses,
        Protocol::AnthropicMessages,
        Protocol::AssemblyaiRt,
    ];

    /// The name written in the catalogue.
    pub fn name(self) -> &'static str {
        match self {
            Protocol::SpeechmaticsRt => "speechmatics-rt",
            Protocol::OpenaiChat => "openai-chat",
            Protocol::OpenaiRealtime => "openai-realtime",
            Protocol::OpenaiResponses => "openai-responses",
            Protocol::AnthropicMessages => "anthropic-messages",
            Protocol::AssemblyaiRt => "assemblyai-rt",
        }
    }

    /// The roles a client of this protocol can fill. Each cleans over its own API (spec 560,
    /// R-18, slice 3).
    pub fn roles(self) -> &'static [Role] {
        match self {
            Protocol::SpeechmaticsRt | Protocol::OpenaiRealtime | Protocol::AssemblyaiRt => {
                &[Role::Speech]
            }
            Protocol::OpenaiChat | Protocol::OpenaiResponses | Protocol::AnthropicMessages => {
                &[Role::Cleanup, Role::Commands]
            }
        }
    }

    /// The URL schemes its endpoint may use.
    pub(super) fn schemes(self) -> &'static [&'static str] {
        match self {
            Protocol::SpeechmaticsRt | Protocol::OpenaiRealtime | Protocol::AssemblyaiRt => {
                &["wss", "ws"]
            }
            Protocol::OpenaiChat | Protocol::OpenaiResponses | Protocol::AnthropicMessages => {
                &["https", "http"]
            }
        }
    }
}

/// One job a model does (spec.md, "Requirements"). Meeting cleanup joins later.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Role {
    Speech,
    Cleanup,
    /// Every task (spec 560, R-18): voice commands' fields, Chat and questions, and email, each
    /// a [`Task`]. The catalogue writes it `tasks`; `commands`, its older name, reads the same
    /// ([`ProviderEntry::roles`]). Its models that call tools are marked `tools`
    /// (specs/27-voice-commands, R-25).
    Commands,
}

impl Role {
    /// The config section that names this role's provider.
    pub fn section(self) -> &'static str {
        match self {
            Role::Speech => "speech",
            Role::Cleanup => "cleanup",
            Role::Commands => "commands",
        }
    }
}

/// A catalogue entry's `roles`: `speech`, `cleanup` and `tasks`, with `commands` read as `tasks`
/// (spec 560, R-18).
fn roles<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Role>, D::Error> {
    Vec::<String>::deserialize(d)?
        .iter()
        .map(|name| match name.as_str() {
            "speech" => Ok(Role::Speech),
            "cleanup" => Ok(Role::Cleanup),
            "tasks" | "commands" => Ok(Role::Commands),
            other => Err(serde::de::Error::custom(format!(
                "{other:?} is not a role: write \"speech\", \"cleanup\" or \"tasks\""
            ))),
        })
        .collect()
}

pub(super) fn yes() -> bool {
    true
}

fn later_in_menus() -> u32 {
    500
}

/// Whether `endpoint` is a server on this Mac: its host is `127.0.0.1`, `localhost` or `[::1]`
/// (R-23). The host is read as the HTTP client reads it, so this says where a request really goes;
/// an address that cannot be read is not on this Mac.
pub fn on_this_mac(endpoint: &str) -> bool {
    url::Url::parse(endpoint)
        .is_ok_and(|url| matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]")))
}

/// What a provider is (R-1).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ProviderEntry {
    /// As people write it: "Speechmatics", "Local server".
    pub name: String,
    pub protocol: Protocol,
    pub endpoint: String,
    /// Where "Get a key" goes.
    #[serde(default)]
    pub key_url: Option<String>,
    /// One line shown beside the key field while there is no key, such as a plan whose credits
    /// pay for it.
    #[serde(default)]
    pub key_note: Option<String>,
    /// One line on what the provider may do with what it is sent, shown on its page in Settings
    /// whether or not there is a key (#1043, AC-5).
    #[serde(default)]
    pub data_note: Option<String>,
    /// Where the provider's own data settings are, linked beside `data_note`.
    #[serde(default)]
    pub data_url: Option<String>,
    /// The roles it is offered for; each must be one its protocol can fill.
    #[serde(deserialize_with = "roles")]
    pub roles: Vec<Role>,
    /// False for a server that needs no key, such as one on this Mac (R-14).
    #[serde(default = "yes")]
    pub key_required: bool,
    /// Another catalogue entry whose key this one uses: one key per provider, whatever the
    /// protocol (D-2). OpenAI speech and OpenAI cleanup share the OpenAI key.
    #[serde(default)]
    pub key_from: Option<String>,
    /// The key can list the models it offers (R-15).
    #[serde(default)]
    pub list_models: bool,
    /// Listed models whose names contain any of these are left out of the menu: embeddings,
    /// speech and image models the role cannot use (R-15, design.md "Model listing").
    #[serde(default)]
    pub hide_models: Vec<String>,
    /// Credit new accounts get, for onboarding's line about it.
    #[serde(default)]
    pub free_credit_usd: Option<f64>,
    /// Place in a role's provider menu, lowest first, after the recommended one (R-7). Entries
    /// without one, such as a user's own, come after the built-in ones.
    #[serde(default = "later_in_menus")]
    pub order: u32,
    /// The models the catalogue knows, recommended first.
    #[serde(default)]
    pub models: Vec<ModelEntry>,
    /// Ports on this Mac where a server like it usually listens, tried in order when the user
    /// picks it (R-22).
    #[serde(default)]
    pub ports: Vec<u16>,
}

/// One model of a provider: its prices and the latency this project measured (R-1, R-19).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ModelEntry {
    pub id: String,
    /// Speech.
    #[serde(default)]
    pub price_per_hour_usd: Option<f64>,
    /// Cleanup.
    #[serde(default)]
    pub price_input_per_million_usd: Option<f64>,
    #[serde(default)]
    pub price_output_per_million_usd: Option<f64>,
    /// An input token read from the provider's prompt cache (spec 922, R-47).
    #[serde(default)]
    pub price_cached_per_million_usd: Option<f64>,
    /// An input token written to it.
    #[serde(default)]
    pub price_cache_write_per_million_usd: Option<f64>,
    /// The day the prices were checked against the provider's page, "YYYY-MM-DD".
    #[serde(default)]
    pub prices_checked: Option<String>,
    /// Cleanup's `reasoning_effort` words for this model, as chat completions takes them;
    /// empty means the field is never sent. Each protocol sends them with the meaning they had
    /// there ([`cleanup_wire`]; spec 560, D-9, slice 3).
    #[serde(default)]
    pub reasoning_effort: Vec<String>,
    /// The reasoning levels a task may ask of this model, in the shared words
    /// ([`REASONING_LEVELS`]), fastest first; empty takes none (spec 560, R-10).
    #[serde(default)]
    pub reasoning: Vec<String>,
    /// The wire value for `off` when it is not the protocol's usual one: `none` on OpenAI's
    /// models, `between_tools` on Claude Sonnet 5.5 (R-11 to R-11b).
    #[serde(default)]
    pub reasoning_off: Option<String>,
    #[serde(default)]
    pub measured: Option<Measured>,
    /// The model calls tools through its chat endpoint, so the Commands row offers it
    /// (specs/27-voice-commands, R-25).
    #[serde(default)]
    pub tools: bool,
    /// The model can hold an answer to a JSON schema, by its provider's documentation
    /// (specs/1293-meetings, 2-1c).
    #[serde(default)]
    pub json_schema: bool,
    /// How well it understood voice commands, one score per split and level this project
    /// measured (specs/1037-commands-model, R-13). Empty for a model never measured.
    #[serde(default)]
    pub commands: Vec<CommandScore>,
    /// The reasoning levels at which it passed the run that lets it be the agent (spec 922, R-7,
    /// R-45). Empty for a model that has not.
    #[serde(default)]
    pub agent: Vec<AgentFit>,
}

/// A passed run of a model as Hyper's agent (spec 922, R-45), at one reasoning level.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct AgentFit {
    /// The level measured, in the shared words ([`REASONING_LEVELS`]); empty for a model that
    /// takes none.
    #[serde(default)]
    pub reasoning: String,
    /// The day it was measured, "YYYY-MM-DD", and the file under `docs/results/`.
    pub measured: String,
    pub source: String,
}

/// One measurement of a model understanding voice commands (spec 1037, R-13): with one split of
/// stages 2 and 3, at one reasoning level, on the project's case set.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CommandScore {
    /// How stages 2 and 3 were run. Only [`JOINED`] is read; any other value is logged and
    /// ignored, so a newer catalogue never stops an older build.
    pub split: String,
    /// The level measured, in the shared words ([`REASONING_LEVELS`]).
    pub reasoning: String,
    /// Asks answered, and how many of them right.
    pub answers: u32,
    pub right: u32,
    /// Stages 2 and 3 together, from the words to the tool call.
    pub p50_ms: u64,
    pub p90_ms: u64,
    pub usd_per_command: f64,
    /// The day it was measured, "YYYY-MM-DD", and the file under `docs/results/`.
    pub measured: String,
    pub source: String,
}

/// The split spec 1037 runs: stages 2 and 3 in one call (R-1).
pub const JOINED: &str = "joined";

impl ModelEntry {
    /// A model the catalogue does not list, typed by hand (R-16): no prices, no measurement.
    pub fn named(id: &str) -> Self {
        ModelEntry {
            id: id.to_owned(),
            ..ModelEntry::default()
        }
    }

    /// Whether a task may ask this model for `level` (spec 560, R-9, R-13): the config check and
    /// the clients ask this one question.
    pub fn takes(&self, level: &str) -> bool {
        self.reasoning.iter().any(|l| l == level)
    }

    /// Cleanup's effort menu and check: `off` (the field left out) and the model's
    /// `reasoning_effort` values, in chat completions' words on every protocol (spec 560, D-9;
    /// [`cleanup_wire`]).
    pub fn cleanup_efforts(&self) -> Vec<String> {
        let mut efforts = vec!["off".to_owned()];
        for effort in &self.reasoning_effort {
            if !efforts.contains(effort) {
                efforts.push(effort.clone());
            }
        }
        efforts
    }
}

/// What a request carries for reasoning, whatever the field is called, so the clients and the
/// migration agree on one mapping (spec 560, R-11 to R-11c, R-32).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReasoningWire {
    /// No reasoning field: the provider's default.
    Omit,
    /// OpenAI's word, as `reasoning_effort` (chat completions) or `reasoning.effort` (Responses).
    Effort(String),
    /// Anthropic's `thinking: {type: "disabled"}`.
    Disabled,
    /// Anthropic's `thinking: {type: "between_tools"}`.
    BetweenTools,
    /// Anthropic's `thinking: {type: "adaptive"}` with `output_config.effort`.
    Adaptive(String),
}

/// What a task at `level` (a shared word, or none) sends on `protocol` to this model (R-11 to
/// R-11c): a level as the API's own word; `off` as the model's `reasoning_off`, else the
/// protocol's usual way (no field on OpenAI's APIs, `disabled` on Anthropic's); no level, no
/// field.
pub fn reasoning_wire(
    protocol: Protocol,
    model: Option<&ModelEntry>,
    level: Option<&str>,
) -> ReasoningWire {
    let off = model.and_then(|m| m.reasoning_off.as_deref());
    let Some(level) = level else {
        return ReasoningWire::Omit;
    };
    match (protocol, level) {
        (Protocol::AnthropicMessages, "off") if off == Some("between_tools") => {
            ReasoningWire::BetweenTools
        }
        (Protocol::AnthropicMessages, "off") => ReasoningWire::Disabled,
        (Protocol::AnthropicMessages, level) => ReasoningWire::Adaptive(level.to_owned()),
        (Protocol::OpenaiResponses, "off") => match off {
            Some("none") => ReasoningWire::Effort("none".to_owned()),
            _ => ReasoningWire::Omit,
        },
        (Protocol::OpenaiChat, "off") => {
            off.map_or(ReasoningWire::Omit, |v| ReasoningWire::Effort(v.to_owned()))
        }
        (Protocol::OpenaiChat | Protocol::OpenaiResponses, level) => {
            ReasoningWire::Effort(level.to_owned())
        }
        (Protocol::SpeechmaticsRt | Protocol::OpenaiRealtime | Protocol::AssemblyaiRt, _) => {
            ReasoningWire::Omit
        }
    }
}

/// What cleanup's `reasoning_effort` sends on its provider's protocol (spec 560, slice 3). The
/// word keeps the meaning it had over chat completions (R-24, R-35): `off` leaves the field out,
/// and any other word is sent as OpenAI's effort, on chat completions and Responses alike.
/// Claude through Anthropic's compatibility layer ignored the word and never thought, so on
/// Messages every word sends the model's way of not thinking, or no field for a model that
/// cannot stop or that the catalogue does not list (issue #641). Where the migration's rules
/// (R-32) give the word a level, it is this wire.
pub fn cleanup_wire(protocol: Protocol, model: Option<&ModelEntry>, effort: &str) -> ReasoningWire {
    match (protocol, effort) {
        // A model the catalogue does not list gets no field: a value it may not take (such as
        // `disabled`) would be a refused request (issue #641).
        (Protocol::AnthropicMessages, _) if model.is_none_or(|m| !m.takes("off")) => {
            ReasoningWire::Omit
        }
        (Protocol::AnthropicMessages, _) => reasoning_wire(protocol, model, Some("off")),
        (_, "off") => ReasoningWire::Omit,
        (_, word) => ReasoningWire::Effort(word.to_owned()),
    }
}

/// The reasoning levels every provider's tasks are set in, fastest first (spec 560, R-10, D-4).
/// `off` stands for each provider's way of not thinking.
pub const REASONING_LEVELS: [&str; 7] = ["off", "minimal", "low", "medium", "high", "xhigh", "max"];

/// A latency this project measured, with the result it comes from (R-18, R-19).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Measured {
    /// Median from key release to text.
    pub release_to_text_ms: u64,
    #[serde(default)]
    pub p90_ms: Option<u64>,
    /// The file under `docs/results/`.
    pub source: String,
}

/// The built-in catalogue file's shape.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Catalogue {
    providers: BTreeMap<String, ProviderEntry>,
}

/// The built-in catalogue, parsed and checked once.
pub(super) fn built_in_providers() -> &'static BTreeMap<String, ProviderEntry> {
    static PROVIDERS: std::sync::OnceLock<BTreeMap<String, ProviderEntry>> =
        std::sync::OnceLock::new();
    PROVIDERS.get_or_init(|| {
        let path = Path::new("default-providers.toml");
        let catalogue: Catalogue =
            super::from_toml_strict(DEFAULT_PROVIDERS).expect("the built-in catalogue parses");
        for (id, entry) in &catalogue.providers {
            validate_provider(id, entry, path).expect("the built-in catalogue is valid");
        }
        catalogue.providers
    })
}
